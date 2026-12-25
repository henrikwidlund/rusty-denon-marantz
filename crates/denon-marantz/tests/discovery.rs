//! Tests of `discover` with a fake SSDP port and a fake receiver.

#![cfg(feature = "discovery")]

mod common;
#[path = "../../denon-marantz-heos/tests/common/local.rs"]
mod local;

use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

use common::{
    AV_RECEIVER_INFO, Fake, FakeSsdp, INVALID_PACING_RULE, Reply, SOUND_BAR_INFO,
    assert_no_requests, avr_x_receiver, avr_x_receiver_with_info, invalid_pacing,
    receiver_with_blank_ids, ssdp_answer,
};
use denon_marantz::{
    ConfigRule, DiscoveredReceiver, DiscoveryConfig, Error, LocationPolicy, Probes, TypeProof,
    discover, discover_until,
};
use denon_marantz_proto::{Brand, ReceiverType};

const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;

/// Settings that search the fake ports and wait a short time.
fn search_config(ssdp: &FakeSsdp, http: &Fake) -> DiscoveryConfig {
    let mut config = DiscoveryConfig::default();
    config.wait = Duration::from_millis(300);
    config.interfaces = Some(vec![LOOPBACK]);
    config.target = ssdp.addr;
    config.probes = Probes::List(vec![(ReceiverType::AvrX, http.port)]);
    config
}

/// Settings whose HTTP pacing is not valid.
fn bad_pacing(mut config: DiscoveryConfig) -> DiscoveryConfig {
    config.http.pacing = invalid_pacing();
    config
}

#[tokio::test]
async fn bad_pacing_is_refused_before_a_search() {
    let http = avr_x_receiver().await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&http))]).await;
    let error = discover(&bad_pacing(search_config(&ssdp, &http)))
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::InvalidConfig(INVALID_PACING_RULE)),
        "{error}"
    );
    assert_eq!(ssdp.requests(), [] as [String; 0]);
    assert_no_requests(&http);
    // The mDNS searches return before they open a socket.
    #[cfg(feature = "mdns")]
    for result in [
        denon_marantz::discover_mdns(&bad_pacing(DiscoveryConfig::default())).await,
        denon_marantz::discover_all(&bad_pacing(DiscoveryConfig::default())).await,
    ] {
        assert!(
            matches!(result, Err(Error::InvalidConfig(INVALID_PACING_RULE))),
            "{result:?}"
        );
    }
}

fn location(http: &Fake) -> String {
    format!("http://127.0.0.1:{}/description.xml", http.port)
}

#[tokio::test]
async fn a_receiver_that_answers_is_found() {
    let http = avr_x_receiver().await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&http))]).await;
    let found = discover(&search_config(&ssdp, &http)).await.unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    let receiver = &found[0];
    assert_eq!(receiver.host, "127.0.0.1");
    assert_eq!(receiver.brand, Brand::Denon);
    assert_eq!(receiver.manufacturer, "Denon");
    assert_eq!(receiver.model_name.as_deref(), Some("Denon AVR-X1600H"));
    assert_eq!(receiver.serial_number.as_deref(), Some("XXX"));
    assert_eq!(receiver.mac_address.as_deref(), Some("0123456789AB"));
    assert_eq!(receiver.type_proof, TypeProof::Read);
    assert!(receiver.friendly_name.is_some());
    // One search for each target.
    let requests = ssdp.requests();
    assert_eq!(requests.len(), 3, "{requests:?}");
    for target in [
        "ssdp:all",
        "upnp:rootdevice",
        "urn:schemas-upnp-org:device:MediaRenderer:1",
    ] {
        assert!(
            requests
                .iter()
                .any(|r| r.contains(&format!("\r\nST: {target}\r\n"))),
            "{target}"
        );
    }
}

#[tokio::test]
async fn blank_ids_are_none() {
    let http = receiver_with_blank_ids().await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&http))]).await;
    let found = discover(&search_config(&ssdp, &http)).await.unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].serial_number, None);
    assert_eq!(found[0].mac_address, None);
}

#[tokio::test]
async fn several_answers_for_one_receiver_give_one_result() {
    let http = avr_x_receiver().await;
    let answer = ssdp_answer(&location(&http));
    let ssdp = FakeSsdp::start(vec![answer.clone(), answer]).await;
    let found = discover(&search_config(&ssdp, &http)).await.unwrap();
    // Two answers for each of the three searches.
    assert_eq!(found.len(), 1, "{found:?}");
    // The description and the device information were fetched once.
    assert_eq!(http.count_path("/description.xml"), 1);
    assert_eq!(http.count_path("/goform/Deviceinfo.xml"), 1);
}

#[tokio::test]
async fn nothing_that_answers_gives_an_empty_list() {
    let http = avr_x_receiver().await;
    let ssdp = FakeSsdp::start(Vec::new()).await;
    assert_eq!(discover(&search_config(&ssdp, &http)).await.unwrap(), []);
}

#[tokio::test]
async fn datagrams_that_are_not_answers_are_ignored() {
    let http = avr_x_receiver().await;
    let answers = vec![
        b"garbage".to_vec(),
        vec![0xFF, 0xFE],
        b"HTTP/1.1 200 OK\r\nST: upnp:rootdevice\r\n\r\n".to_vec(),
        // A location that is not used: other scheme, public address, name.
        ssdp_answer("https://127.0.0.1/description.xml"),
        ssdp_answer("http://93.184.216.34/description.xml"),
        ssdp_answer("http://receiver.invalid/description.xml"),
        ssdp_answer("not a url"),
    ];
    let ssdp = FakeSsdp::start(answers).await;
    assert_eq!(discover(&search_config(&ssdp, &http)).await.unwrap(), []);
    assert!(http.requests().is_empty(), "{:?}", http.requests());
}

#[tokio::test]
async fn a_strict_policy_needs_the_address_of_the_sender() {
    let http = avr_x_receiver().await;
    // The answer comes from 127.0.0.1, the location is another loopback address.
    let other = format!("http://127.0.0.2:{}/description.xml", http.port);
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&other)]).await;
    let mut strict = search_config(&ssdp, &http);
    strict.locations = LocationPolicy::SameHost;
    assert_eq!(discover(&strict).await.unwrap(), []);
    assert!(http.requests().is_empty(), "{:?}", http.requests());

    let same = FakeSsdp::start(vec![ssdp_answer(&location(&http))]).await;
    let mut strict = search_config(&same, &http);
    strict.locations = LocationPolicy::SameHost;
    assert_eq!(discover(&strict).await.unwrap().len(), 1);
}

#[tokio::test]
async fn other_devices_are_left_out() {
    // Another maker.
    let other_maker = Fake::start(|seen| match seen.path.as_str() {
        "/description.xml" => Reply::Body(
            b"<root xmlns=\"urn:schemas-upnp-org:device-1-0\"><device>\
              <deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>\
              <manufacturer>Sonos</manufacturer><modelName>Play:1</modelName>\
              <serialNumber>1</serialNumber><friendlyName>Kitchen</friendlyName>\
              </device></root>"
                .to_vec(),
        ),
        _ => Reply::Status(404),
    })
    .await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&other_maker))]).await;
    assert_eq!(
        discover(&search_config(&ssdp, &other_maker)).await.unwrap(),
        []
    );

    // A Denon device that says that it is not an AV receiver.
    let speaker = avr_x_receiver_with_info(SOUND_BAR_INFO).await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&speaker))]).await;
    assert_eq!(discover(&search_config(&ssdp, &speaker)).await.unwrap(), []);

    // A page that is not there: nothing to read.
    let missing = Fake::start(|_| Reply::Status(404)).await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&missing))]).await;
    assert_eq!(discover(&search_config(&ssdp, &missing)).await.unwrap(), []);
}

#[tokio::test]
async fn a_receiver_with_a_category_or_without_device_information_is_kept() {
    let with_category = avr_x_receiver_with_info(AV_RECEIVER_INFO).await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&with_category))]).await;
    assert_eq!(
        discover(&search_config(&ssdp, &with_category))
            .await
            .unwrap()
            .len(),
        1
    );

    // No answer to the device information: older receivers have none.
    let http = Fake::start(|seen| match seen.path.as_str() {
        "/description.xml" => Reply::Body(common::DESCRIPTION.to_vec()),
        _ => Reply::Status(404),
    })
    .await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&http))]).await;
    assert_eq!(
        discover(&search_config(&ssdp, &http)).await.unwrap().len(),
        1
    );
}

#[tokio::test]
async fn a_device_is_kept_without_the_device_information_if_it_is_not_asked() {
    let http = avr_x_receiver().await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&http))]).await;
    let mut config = search_config(&ssdp, &http);
    config.probes = Probes::Skip;
    let found = discover(&config).await.unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].type_proof, TypeProof::Failed);
    assert_eq!(found[0].mac_address, None);
    assert_eq!(http.count_path("/goform/Deviceinfo.xml"), 0);
}

#[tokio::test]
async fn an_empty_probe_list_is_refused_before_a_search() {
    let http = avr_x_receiver().await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&http))]).await;
    let mut config = search_config(&ssdp, &http);
    config.probes = Probes::List(Vec::new());
    let error = discover(&config).await.unwrap_err();
    assert!(
        matches!(error, Error::InvalidConfig(ConfigRule::NoProbes)),
        "{error}"
    );
    assert_eq!(ssdp.requests(), [] as [String; 0]);
    assert_no_requests(&http);
}

#[tokio::test]
async fn the_locations_of_one_search_have_a_limit() {
    // A device that answers with many locations. None has a description.
    let http = Fake::start(|_| Reply::Status(404)).await;
    let answers = (0..80)
        .map(|n| ssdp_answer(&format!("http://127.0.0.1:{}/{n}.xml", http.port)))
        .collect();
    let ssdp = FakeSsdp::start(answers).await;
    assert_eq!(discover(&search_config(&ssdp, &http)).await.unwrap(), []);
    assert_eq!(http.requests().len(), 64);
}

#[tokio::test]
async fn an_address_that_cannot_send_is_skipped() {
    let http = avr_x_receiver().await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&http))]).await;
    // 203.0.113.1 is not an address of this computer.
    let bad = Ipv4Addr::new(203, 0, 113, 1);
    let mut mixed = search_config(&ssdp, &http);
    mixed.interfaces = Some(vec![bad, LOOPBACK]);
    assert_eq!(discover(&mixed).await.unwrap().len(), 1);

    let mut only_bad = search_config(&ssdp, &http);
    only_bad.interfaces = Some(vec![bad]);
    let error = discover(&only_bad).await.unwrap_err();
    assert!(matches!(error, Error::Network { .. }), "{error:?}");
    assert!(error.is_network());
}

#[tokio::test]
async fn no_addresses_to_search_from_is_an_empty_list() {
    let http = avr_x_receiver().await;
    let ssdp = FakeSsdp::start(Vec::new()).await;
    let mut none = search_config(&ssdp, &http);
    none.interfaces = Some(Vec::new());
    assert_eq!(discover(&none).await.unwrap(), []);
    assert_eq!(ssdp.requests(), Vec::<String>::new());
}

#[tokio::test]
async fn a_search_until_a_match_ends_when_the_receiver_is_found() {
    let http = avr_x_receiver().await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&http))]).await;
    let mut long = search_config(&ssdp, &http);
    long.wait = Duration::from_secs(30);
    let started = Instant::now();
    let found = discover_until(&long, |r| r.mac_address.as_deref() == Some("0123456789AB"))
        .await
        .unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].serial_number.as_deref(), Some("XXX"));
}

#[tokio::test]
async fn a_search_until_a_match_without_a_match_is_a_normal_search_with_its_errors() {
    let http = avr_x_receiver().await;
    let ssdp = FakeSsdp::start(vec![ssdp_answer(&location(&http))]).await;
    let config = search_config(&ssdp, &http);
    let started = Instant::now();
    let found = discover_until(&config, |r| r.serial_number.as_deref() == Some("other"))
        .await
        .unwrap();
    assert!(started.elapsed() >= config.wait, "{:?}", started.elapsed());
    assert_eq!(found, discover(&config).await.unwrap());
    assert_eq!(found.len(), 1, "{found:?}");

    let mut only_bad = config;
    only_bad.interfaces = Some(vec![Ipv4Addr::new(203, 0, 113, 1)]);
    let error = discover_until(&only_bad, |_| true).await.unwrap_err();
    assert!(error.is_network(), "{error:?}");
}

#[test]
fn a_found_receiver_can_be_made_by_hand() {
    let mut receiver = DiscoveredReceiver::new("host", Brand::Marantz, "Marantz");
    receiver.model_name = Some("CINEMA 50".to_owned());
    assert_eq!(receiver.host, "host");
    assert_eq!(receiver.type_proof, TypeProof::Failed);
    assert_eq!(receiver.model_name.as_deref(), Some("CINEMA 50"));
}
