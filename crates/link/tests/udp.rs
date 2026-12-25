//! The line at home: whom it finds, and whom it does not speak to.

use gem_link::udp::{self, Udp};
use gem_link::tuning::DOOR;
use gem_link::{Line, Peer};

#[test]
fn only_an_address_at_home_is_one() {
    for (text, door) in [("192.168.1.7", DOOR), (" 10.0.0.2:9 ", 9), ("172.16.4.4:65535", 65535), ("127.0.0.1", DOOR), ("169.254.3.3", DOOR), ("[fd00::1]:80", 80), ("::1", DOOR)] {
        assert_eq!(Udp::find(text).map(|p| p.door), Some(door), "{text}");
    }
    for text in ["", ".", "8.8.8.8", "8.8.8.8:4777", "203.0.113.5:7000", "172.32.0.1", "100.64.0.1", "2001:db8::1", "example.com", "localhost", "localhost:80", "192.168.1", "192.168.1.256", "192.168.1.7:", "192.168.1.7:0", "192.168.1.7:70000", "0.0.0.0", "::", "255.255.255.255", "224.0.0.1", "::ffff:8.8.8.8"] {
        assert_eq!(Udp::find(text), None, "{text}");
    }
}

#[test]
fn it_says_what_the_others_have_to_type() {
    let l = Udp::at("127.0.0.1:0").unwrap();
    let typed = l.typed().unwrap();
    assert_eq!(Udp::find(&typed), Some(udp::peer(l.me().unwrap())), "{typed}");
    let mut from = Udp::to(Udp::find(&typed).unwrap()).unwrap();
    assert!(from.me().unwrap().ip().is_loopback(), "whoever calls their own machine stays in it");
    // To somewhere else nothing goes out, and it is no fault either.
    from.send(Peer { at: 0x0808_0808 | 0xffff << 32, door: 53 }, b"hello");
    from.send(Udp::find(&typed).unwrap(), b"hello");
    let (mut l, mut b) = (l, vec![]);
    let heard = (0..200).find_map(|_| { std::thread::sleep(std::time::Duration::from_millis(5)); l.hear(&mut b) });
    assert_eq!((heard, &b[..]), (Some(udp::peer(from.me().unwrap())), &b"hello"[..]));
}
