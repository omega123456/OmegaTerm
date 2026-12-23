use std::collections::BTreeSet;

use omegaterm_engine::command_line::history_names::{of_distribution, of_server};
use omegaterm_engine::contract::remote::ServerName;
use omegaterm_engine::shells::remote::connection::Server;

#[test]
fn a_history_name_has_only_characters_that_fish_allows() {
    let name = of_distribution("Ubuntu-22.04 é_x");
    assert_eq!(name, "wsl__55buntu_2d22_2e04_20_c3_a9_5fx");
    let is_allowed = |character: char| character.is_ascii_alphanumeric() || character == '_';
    assert!(name.chars().all(is_allowed));
}

#[test]
fn two_distributions_never_share_a_history_even_where_case_does_not_count() {
    let distributions = [
        "debian", "Debian", "DEBIAN", "a-b", "a_b", "a b", "a_2db", "a.b", "ab",
    ];
    let names: BTreeSet<String> = distributions
        .into_iter()
        .map(|distribution| of_distribution(distribution).to_lowercase())
        .collect();
    assert_eq!(names.len(), distributions.len());
}

fn server_at(host: &str, port: &str) -> Server {
    Server {
        name: ServerName::new("any name"),
        host: host.into(),
        port: port.into(),
        user: "me".into(),
    }
}

#[test]
fn the_history_of_a_server_is_named_after_its_resolved_host() {
    let name = |host: &str, port: &str| of_server(&server_at(host, port));
    assert_eq!(name("web1.example.com", "22"), "ssh_web1_2eexample_2ecom");
    assert_eq!(name("WEB1.example.com", "22"), "ssh_web1_2eexample_2ecom");
    assert_eq!(name("web1", "2222"), "ssh_web1_202222");
    assert_eq!(name("../../etc", "22"), "ssh__2e_2e_2f_2e_2e_2fetc");
}

#[test]
fn servers_and_distributions_never_share_a_history() {
    let servers = [
        ("web1", "22"),
        ("web1", "2222"),
        ("web1_2222", "22"),
        ("web1:2222", "22"),
        ("fe80::1", "2222"),
        ("fe80::1:2222", "22"),
    ];
    let names = servers.map(|(host, port)| of_server(&server_at(host, port)));
    let names: BTreeSet<String> = names.into_iter().chain([of_distribution("web1")]).collect();
    assert_eq!(names.len(), servers.len() + 1);
}
