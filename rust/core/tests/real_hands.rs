//! Landmarks of real hands, measured by running the bundled model on MediaPipe's
//! public test photos. Synthetic hands are too tidy to catch every mistake.

// Measured coordinates that happen to resemble pi are not pi.
#![allow(clippy::approx_constant)]

use tht_core::{Engine, Event, Hand, Pose, Rotation, Settings, Vec2, landmark::COUNT};

struct Photo {
    name: &'static str,
    size: (f32, f32),
    points: [(f32, f32); COUNT],
    pose: Option<Pose>,
}

#[rustfmt::skip]
const PHOTOS: [Photo; 6] = [
    Photo { name: "thumb_up", size: (382.0, 406.0), pose: Some(Pose::ThumbUp), points: [
        (0.6384, 0.6720), (0.6343, 0.5364), (0.5742, 0.4125), (0.4987, 0.3256), (0.4740, 0.2513), (0.4076, 0.4718), (0.3372, 0.4679), (0.4416, 0.5101), (0.4804, 0.5190), (0.3926, 0.5499), (0.3404, 0.5567), (0.4613, 0.5834), (0.4705, 0.5643), (0.3927, 0.6188), (0.3431, 0.6281), (0.4498, 0.6429), (0.4639, 0.6219), (0.3920, 0.6817), (0.3582, 0.6984), (0.4272, 0.6988), (0.4446, 0.6872),
    ] },
    Photo { name: "victory", size: (342.0, 362.0), pose: Some(Pose::Victory), points: [
        (0.5158, 0.8043), (0.6059, 0.7111), (0.6285, 0.5887), (0.5268, 0.5203), (0.4244, 0.4987), (0.5592, 0.4488), (0.5766, 0.3227), (0.5795, 0.2419), (0.5828, 0.1696), (0.4684, 0.4598), (0.4429, 0.3165), (0.4268, 0.2227), (0.4074, 0.1431), (0.3945, 0.5058), (0.3630, 0.4397), (0.4169, 0.5267), (0.4501, 0.5943), (0.3310, 0.5724), (0.3100, 0.5033), (0.3566, 0.5564), (0.3939, 0.6106),
    ] },
    Photo { name: "pointing_up", size: (358.0, 376.0), pose: None, points: [
        (0.4790, 0.7421), (0.5407, 0.6617), (0.5779, 0.5600), (0.5262, 0.5016), (0.4425, 0.4947), (0.4724, 0.4386), (0.4800, 0.3282), (0.4843, 0.2590), (0.4742, 0.1961), (0.3910, 0.4716), (0.4176, 0.4224), (0.4577, 0.5232), (0.4513, 0.5553), (0.3312, 0.5177), (0.3570, 0.4872), (0.4078, 0.5738), (0.4003, 0.5930), (0.2785, 0.5739), (0.3092, 0.5395), (0.3550, 0.5918), (0.3486, 0.6105),
    ] },
    Photo { name: "fist", size: (358.0, 354.0), pose: Some(Pose::Fist), points: [
        (0.4778, 0.6608), (0.6127, 0.5584), (0.7110, 0.4322), (0.6838, 0.3204), (0.5601, 0.3197), (0.6088, 0.3072), (0.6293, 0.2133), (0.6253, 0.3260), (0.6084, 0.3670), (0.5162, 0.3221), (0.5298, 0.2477), (0.5488, 0.3803), (0.5444, 0.3882), (0.4321, 0.3491), (0.4489, 0.2756), (0.4773, 0.3959), (0.4674, 0.4080), (0.3483, 0.3778), (0.3861, 0.3276), (0.4112, 0.3972), (0.3935, 0.4115),
    ] },
    Photo { name: "woman_hands", size: (640.0, 960.0), pose: Some(Pose::Palm), points: [
        (0.3936, 0.7073), (0.3439, 0.7511), (0.2715, 0.7741), (0.2081, 0.7798), (0.1566, 0.7830), (0.2019, 0.7283), (0.1329, 0.7432), (0.0948, 0.7588), (0.0645, 0.7745), (0.1923, 0.7011), (0.1110, 0.7079), (0.0591, 0.7205), (0.0182, 0.7360), (0.1989, 0.6774), (0.1219, 0.6760), (0.0731, 0.6860), (0.0330, 0.6998), (0.2207, 0.6551), (0.1601, 0.6466), (0.1195, 0.6483), (0.0820, 0.6555),
    ] },
    Photo { name: "right_hands", size: (720.0, 382.0), pose: Some(Pose::Palm), points: [
        (0.8102, 0.9245), (0.7112, 0.8815), (0.6409, 0.7598), (0.5945, 0.6224), (0.5482, 0.5358), (0.6948, 0.5729), (0.6668, 0.3700), (0.6518, 0.2420), (0.6439, 0.1348), (0.7547, 0.5460), (0.7458, 0.3176), (0.7411, 0.1691), (0.7384, 0.0537), (0.8095, 0.5568), (0.8174, 0.3488), (0.8235, 0.2081), (0.8260, 0.1031), (0.8578, 0.5864), (0.8800, 0.4233), (0.8935, 0.3223), (0.9048, 0.2366),
    ] },
];

fn hand(photo: &Photo) -> Hand {
    let raw = photo.points.map(|(x, y)| Vec2::new(x, y));
    Hand::from_camera(&raw, photo.size.0, photo.size.1, Rotation::Deg0, true)
}

#[test]
fn real_hands_are_classified_correctly() {
    for photo in &PHOTOS {
        assert_eq!(hand(photo).pose(), photo.pose, "{}", photo.name);
    }
}

/// None of these people is pinching, whatever their thumb happens to touch.
#[test]
fn real_hands_that_do_not_pinch_never_click_or_go_back() {
    for photo in PHOTOS.iter().filter(|p| p.pose != Some(Pose::ThumbUp)) {
        let mut engine = Engine::new(Settings::default(), 1080.0, 2400.0);
        for i in 0..20 {
            let out = engine.process(Some(&hand(photo)), f64::from(i) / 30.0);
            assert_eq!(out.event, Event::None, "{} frame {i}", photo.name);
        }
    }
}

/// The owner showing how scrolling should feel, filmed at 30 frames per second: thumb and middle
/// finger together, index finger moving like on a mouse wheel.
fn play(recording: &str, settings: Settings) -> Vec<(f64, tht_core::Output)> {
    let mut engine = Engine::new(settings, 1080.0, 2400.0);
    let mut log = vec![];
    for (i, hand) in hands(recording).iter().enumerate() {
        let time = i as f64 / 30.0;
        log.push((time, engine.process(hand.as_ref(), time)));
    }
    log
}

fn hands(recording: &str) -> Vec<Option<Hand>> {
    noisy_hands(recording, || 0.0)
}

/// `noise` is added to every coordinate, in thousandths of the image height.
fn noisy_hands(recording: &str, mut noise: impl FnMut() -> f32) -> Vec<Option<Hand>> {
    let mut read = |line: &str| {
        let v: Vec<f32> = line.split(' ').filter_map(|n| n.parse().ok()).collect();
        (v.len() == COUNT * 5).then(|| {
            let raw = std::array::from_fn(|i| {
                let error = Vec2::new(noise() * 1.78, noise());
                (Vec2::new(v[i * 2], v[i * 2 + 1]) + error) * 0.001
            });
            let space = std::array::from_fn(|i| {
                std::array::from_fn(|c| v[COUNT * 2 + i * 3 + c] / 10_000.0)
            });
            Hand::from_camera(&raw, 720.0, 1280.0, Rotation::Deg0, false).with_space(&space)
        })
    };
    recording.lines().map(&mut read).collect()
}

const CURL: &str = include_str!("data/wheel_curl.txt");
const TILT: &str = include_str!("data/wheel_tilt.txt");

#[test]
fn every_filmed_finger_stroke_scrolls_once_and_only_down() {
    for (name, recording, strokes) in [("curl", CURL, 3..=4), ("tilt", TILT, 4..=5)] {
        let log = play(recording, Settings::default());
        let at = |event| {
            let of = log.iter().filter(move |(_, o)| o.event == event);
            of.map(|(t, _)| (t * 100.0).round() / 100.0)
                .collect::<Vec<_>>()
        };
        let (down, up) = (at(Event::Down), at(Event::Up));
        println!("{name}: down {down:?} up {up:?}");
        assert!(strokes.contains(&down.len()), "{name}: {down:?}");
        assert_eq!(down.len(), up.len(), "{name}");
        for (_, o) in &log {
            use Event::{Down, Move, None, Up};
            assert!(matches!(o.event, None | Down | Move | Up), "{name}: {o:?}");
            assert!(o.fling.y <= 0.0, "{name}: never back up");
            if o.event == Up {
                assert!(o.fling.y * 2400.0 < -1500.0, "{name}: {:?}", o.fling);
            }
        }
        // Once scrolling has begun, the cursor stays where it is.
        let first = log
            .iter()
            .position(|(_, o)| o.event == Event::Down)
            .unwrap();
        let still = log[first].1.cursor;
        assert!(
            log[first..].iter().all(|(_, o)| o.cursor == still),
            "{name}"
        );
    }
}

/// Keeping thumb and middle finger together is not scrolling, although the resting index finger
/// wanders. Plays the still parts of the films back and forth for 20 seconds each.
#[test]
fn a_resting_grip_never_scrolls() {
    for (name, recording, from, to) in [
        ("curl, up", CURL, 24, 30),
        ("curl, up again", CURL, 47, 54),
        ("curl, up at the end", CURL, 91, 106),
        ("curl, down", CURL, 37, 41),
        ("tilt, half way", TILT, 29, 46),
        ("tilt, wandering", TILT, 47, 61),
        ("tilt, up", TILT, 78, 86),
        ("tilt, slowly up", TILT, 100, 109),
        ("tilt, down", TILT, 14, 20),
    ] {
        // About 1 % of the palm, bell shaped. Version 0.1.6 scrolled 17 times a minute with it.
        let mut seed = 1u64;
        let mut noise = || {
            let mut sum = 0.0;
            for _ in 0..12 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                sum += (seed % 10_000) as f32 / 10_000.0;
            }
            (sum - 6.0) * 4.0
        };
        let takes: Vec<_> = (0..12)
            .map(|_| noisy_hands(recording, &mut noise))
            .collect();
        let mut engine = Engine::new(Settings::default(), 1080.0, 2400.0);
        let span = to - from;
        for i in 0..600 {
            let k = i % (2 * span);
            let k = from + if k < span { k } else { 2 * span - k };
            let out = engine.process(takes[i % 12][k].as_ref(), i as f64 / 30.0);
            assert_eq!(out.event, Event::None, "{name}, picture {i}");
        }
    }
}
