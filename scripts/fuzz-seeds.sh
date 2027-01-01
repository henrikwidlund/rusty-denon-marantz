#!/usr/bin/env bash
# Writes seed inputs for the fuzz targets into DIR/<target> and prints the
# name of each target that got seed inputs, one per line.
#
# Usage: fuzz-seeds.sh [DIR]
#
# DIR is fuzz/corpus by default, where `cargo fuzz run <target>` reads its
# inputs. Use an empty folder to run a target with the seed inputs alone:
# `cargo +nightly fuzz run <target> DIR/<target> -- -runs=0`.
#
# With no inputs, a short run of most targets makes no input that the
# parser accepts in full, for example an XML page with values, a list with
# its end line or a HEOS event. The checks of the target for parsed values
# then do not run. The seed inputs are test data of the crates and short
# inputs that this script writes. fuzz/corpus is not committed.
#
# The seed inputs follow the input layout of each target:
# - `telnet_stream`: the first 3 bytes give chunks of 2 bytes. Then come a
#   line of 8193 bytes, which passes the telnet line limit of 8192 bytes in
#   the chunk that ends it, a line of 9000 bytes, which passes the limit
#   before its end, and a short line.
# - `appcommand_response`: the first byte is the number of items. The
#   second byte is the place of the first command in the list of the
#   target (`start_of`).
# - `status_page`: the input is split in the middle into two pages, so a
#   seed input is the same page twice.
# - `heos_stream`: `D?` at the start gives chunks of 64 bytes.
# - `telnet_state` and `telnet_answers`: the first byte is a flag. The seed
#   input starts with an empty line, so the first byte is the line end. For
#   `telnet_state` it is a carriage return, which sets a receiver with one
#   zone. For `telnet_answers` it is a line feed, which selects Denon: the
#   `MSSMART1` line is a Marantz answer that must match `MS?` with Denon.
set -euo pipefail
corpus=fuzz/corpus
if [[ $# -gt 0 ]]; then
    mkdir -p -- "$1"
    corpus=$(CDPATH= cd -- "$1" && pwd)
fi
CDPATH= cd -- "$(dirname -- "$0")/.."

xml=crates/denon-marantz-proto/tests/data/xml
heos=crates/denon-marantz-heos-proto/tests/data/a10h.jsonl
seeded="telnet_stream appcommand_response command_text device_xml heos_stream now_playing"
seeded="$seeded sound_mode_list ssdp status_page telnet_answers telnet_state"
seeded="$seeded web_interface_pages"
for target in $seeded; do
    mkdir -p "$corpus/$target"
done

# Prints the byte with the value $1.
byte() {
    local value=$1
    # shellcheck disable=SC2059
    printf "\\$(printf '%03o' "$value")"
}

# Prints the place of the first command of the AppCommand answer file $1 in
# the command list of `fuzz/fuzz_targets/appcommand_response.rs`.
start_of() {
    case $1 in
        # An answer with settings can have more items than the list has
        # commands with a name, so it starts at the first command.
        *AppCommand0300-settings*) echo 0 ;;
        # `GET_OUTPUT_SETTINGS`.
        *AppCommand0300-outputsettings*) echo 18 ;;
        # `GET_AUDYSSEY`, the first command with a name.
        *AppCommand0300*) echo 13 ;;
        # `GET_FRIENDLY_NAME`.
        *-setup*) echo 12 ;;
        # `GET_SURROUND_MODE_STATUS`.
        *soundmode*) echo 7 ;;
        # `GET_TONE_CONTROL`.
        *tonecontrol*) echo 8 ;;
        # An update answer with all 11 items starts with
        # `GET_ALL_ZONE_POWER_STATUS`. A shorter one does not follow the list.
        *) echo 0 ;;
    esac
}

{
    printf 'AAA'
    head -c 8193 /dev/zero | tr '\0' A
    printf '\r'
    head -c 9000 /dev/zero | tr '\0' A
    printf '\rPWON\r'
} > "$corpus/telnet_stream/long_lines"
cp "$xml"/*Deviceinfo*.xml "$xml"/*description*.xml "$corpus/device_xml/"
cp "$xml"/*formNetAudio*.xml "$xml"/*formTuner*.xml "$corpus/now_playing/"
cp "$xml"/*-web-*.xml "$corpus/web_interface_pages/"
for file in "$xml"/*AppCommand*.xml; do
    name=$(basename "$file")
    # A file with no item makes grep fail.
    items=$({ grep -o -e "<cmd" -e "<error" "$file" || true; } | wc -l)
    {
        byte "$((items))"
        byte "$(start_of "$name")"
        cat "$file"
    } > "$corpus/appcommand_response/$name"
done
for file in "$xml"/*Zone*Xml*.xml; do
    cat "$file" "$file" > "$corpus/status_page/$(basename "$file")"
done
count=0
while IFS= read -r line; do
    count=$((count + 1))
    printf 'D?%s\r\n' "$line" > "$corpus/heos_stream/line_$count"
done < "$heos"
{
    printf 'D?'
    printf '{"heos": {"command": "player/%s", "result": "%s", "message": "%s"}}\r\n' \
        get_volume success 'pid=1&level=20' \
        get_mute success 'pid=1&state=on' \
        get_volume fail 'eid=2&text=ID Not Valid&pid=1'
} > "$corpus/heos_stream/more"
printf '%s\r' 'OPSMLALL MOV011Stereo' 'OPSMLALL MOV020Multi Ch In' \
    'OPSMLALL MUS030Multi Ch Stereo' 'OPSMLALL END' 'Stereo' 'MULTI CH IN' \
    'MCH STEREO' 'Dolby Surround' 'MOVIE' 'PURE DIRECT' 'DOLBY ATMOS' \
    > "$corpus/sound_mode_list/list"
printf '%s\r' 'OPSMLALL MOV010Dolby Atmos' \
    'OPSMLALL MUS030Multi Channel Stereo' 'OPSMLALL END' \
    'DOLBY AUDIO - DOLBY SURROUND' 'MCH STEREO' 'DOLBY ATMOS' \
    > "$corpus/sound_mode_list/list_atmos"
printf '%s\r' '' 'PWON' 'MV50' 'SIDVD' 'Z2ON' 'Z2CD' 'Z250' 'CVFL 50' 'CVC 51' \
    'CVSW 50' 'CVTTR 50' 'CVEND' 'SSLEVFL 505' 'SSLEV END' 'PSBAS 50' 'PSTRE 52' \
    'Z2PSBAS 50' 'PSCLV 50' 'PSSWL 495' 'PSSWL2 50' 'BTLEV 30' 'MSQUICK1' \
    'Z2QUICK2' 'SSQSNZMAQS1 Night' 'SSQSNZMA END' 'TFAN009040' 'TFHD008750' \
    'TFANNAME BBC R4' 'TPAN05' 'OPTPN03KEXP     009250' 'SSTTRLEV 50' \
    'OPDLSSL1TYP BC' 'Z2CVFL 50' 'Z2CVFR 50' 'OPDLSSL1NAME X' 'OPDLSSL1COLOR RED' \
    'OPDLS END' 'SSINFAISFSV 48K' 'SSFUNSAT/CBL Sat' 'SSFUN END' '@1CD' \
    '@RCD=Disc' > "$corpus/telnet_state/lines"
printf '%s\n' '' '>MV?' '>CV?' 'CVFL 50' 'CVC 50' '>TFAN?' 'TFANNAME BBC R4' \
    'TFAN009040' 'CVEND' '>SSFUN ?' '>PW?' 'PWON' 'SSFUNCD CD' '<' 'SSFUN END' \
    '>MS?' 'MSSMART1' '>DA ?' 'DADRC HLF' '<<' > "$corpus/telnet_answers/lists"
location='LOCATION: http://192.0.2.1:60006/upnp/desc.xml'
printf '%s\r\n' 'HTTP/1.1 200 OK' "$location" 'ST: upnp:rootdevice' \
    'USN: uuid:1' 'SERVER: x' '' > "$corpus/ssdp/answer"
printf '%s\r\n' 'NOTIFY * HTTP/1.1' "$location" 'NT: upnp:rootdevice' \
    'NTS: ssdp:alive' '' > "$corpus/ssdp/alive"
printf 'PSDIRAC 1' > "$corpus/command_text/dirac_slot"

printf '%s\n' $seeded
