//! Ping to the places where games have their servers. Counter-Strike's come from Valve's own list, which is always up to date.
//! Most other games do not tell, but rent in the same big cities, so those are measured at Amazon's data centres there.

use crate::drivers::Web;
use crate::lag::{knock, ping, sum_up, Pings};
use serde::Serialize;
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::time::Duration;

const VALVE: &str = "https://api.steampowered.com/ISteamApps/GetSDRConfig/v1/?appid=730";
const CITIES: &[(&str, &str)] = &[
    ("Stockholm", "eu-north-1"), ("Frankfurt", "eu-central-1"), ("London", "eu-west-2"), ("Paris", "eu-west-3"), ("Dublin", "eu-west-1"), ("Madrid", "eu-south-2"), ("Milan", "eu-south-1"), ("Virginia", "us-east-1"), ("Ohio", "us-east-2"),
    ("Oregon", "us-west-2"), ("California", "us-west-1"), ("São Paulo", "sa-east-1"), ("Bahrain", "me-south-1"), ("Mumbai", "ap-south-1"), ("Singapore", "ap-southeast-1"), ("Tokyo", "ap-northeast-1"), ("Seoul", "ap-northeast-2"), ("Sydney", "ap-southeast-2"),
];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Place {
    pub name: String,
    pub ping: Pings,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Found {
    pub cs2: Vec<Place>,
    pub cities: Vec<Place>,
    /// Why Valve's list is missing.
    pub note: Option<String>,
}

/// Every place with relays of its own, and at most three addresses there.
pub fn valve_places(json: &str) -> Vec<(String, Vec<Ipv4Addr>)> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let Some(pops) = v["pops"].as_object() else { return Vec::new() };
    pops.values().filter_map(|p| {
        let at: Vec<Ipv4Addr> = p["relays"].as_array()?.iter().filter_map(|r| r["ipv4"].as_str()?.parse().ok()).filter(|a: &Ipv4Addr| !a.is_private() && !a.is_loopback() && !a.is_unspecified()).take(3).collect();
        // "Datapacket Frankfurt (Germany)" and "Frankfurt (Germany)" are both shown, because the game can use either.
        (!at.is_empty()).then(|| (p["desc"].as_str().unwrap_or("").trim().to_string(), at)).filter(|p| !p.0.is_empty())
    }).take(100).collect()
}

const TIMES: usize = 6;

/// The first of the addresses that answers.
fn ping_place(at: &[Ipv4Addr]) -> Option<Pings> {
    at.iter().find(|a| ping(**a, 900).is_some()).and_then(|a| {
        sum_up(&(0..TIMES).map(|_| { std::thread::sleep(Duration::from_millis(60)); ping(*a, 900) }).collect::<Vec<_>>())
    })
}

fn knock_place(region: &str) -> Option<Pings> {
    // The name is looked up first, so that it does not count as ping.
    let at = format!("ec2.{region}.amazonaws.com:443").to_socket_addrs().ok()?.find_map(|a| match a { SocketAddr::V4(a) => Some(*a.ip()), _ => None })?;
    knock(at, 443, Duration::from_millis(1500))?;
    sum_up(&(0..TIMES).map(|_| { std::thread::sleep(Duration::from_millis(60)); knock(at, 443, Duration::from_millis(1500)) }).collect::<Vec<_>>())
}

pub fn look(web: &dyn Web) -> Result<Found, String> {
    let list = web.get(VALVE);
    let note = list.as_ref().err().map(|e| format!("Valve's list of servers could not be read ({e})."));
    let places = valve_places(list.as_deref().unwrap_or_default());
    let mut found = std::thread::scope(|s| {
        let cs2: Vec<_> = places.iter().map(|(name, at)| s.spawn(move || ping_place(at).map(|ping| Place { name: name.clone(), ping }))).collect();
        let cities: Vec<_> = CITIES.iter().map(|(name, region)| s.spawn(move || knock_place(region).map(|ping| Place { name: name.to_string(), ping }))).collect();
        Found { cs2: cs2.into_iter().filter_map(|t| t.join().ok().flatten()).collect(), cities: cities.into_iter().filter_map(|t| t.join().ok().flatten()).collect(), note }
    });
    for l in [&mut found.cs2, &mut found.cities] {
        l.sort_by(|a, b| a.ping.usual_ms.total_cmp(&b.ping.usual_ms));
    }
    if found.note.is_none() && found.cs2.is_empty() {
        found.note = Some("Valve's servers did not answer a ping. Some networks block it.".into());
    }
    if found.cs2.is_empty() && found.cities.is_empty() { Err("No server answered. Check the connection and try again.".into()) } else { Ok(found) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valves_list_is_read() {
        let p = valve_places(r#"{"revision":1,"pops":{"sto":{"desc":"Stockholm - Kista (Sweden)","geo":[17.9,59.4],"relays":[{"ipv4":"162.254.198.41"},{"ipv4":"1.2.3.4"},{"ipv4":"1.2.3.5"},{"ipv4":"1.2.3.6"}]},"hel":{"desc":"Hetzner Helsinki (Finland)"},"bad":{"desc":"Home","relays":[{"ipv4":"192.168.1.1"},{"ipv4":"x"}]}}}"#);
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].0.as_str(), p[0].1.len()), ("Stockholm - Kista (Sweden)", 3));
        for odd in ["", "[]", r#"{"pops":[]}"#, r#"{"pops":{"a":1}}"#] {
            assert!(valve_places(odd).is_empty());
        }
    }

    /// Run by CI with [makers].
    #[test]
    #[ignore = "needs the internet"]
    fn the_places_answer() {
        println!("{:#?}", look(&crate::drivers::Internet));
    }
}
