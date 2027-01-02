//! What somebody looks like, for the system to show beside what Lihua tells of
//! them. It is what stands beside their letters in the app, as one picture.

use std::time::{Duration, Instant};

use lihua_core::{Result, Store, notice::Sender};
use resvg::{
    render,
    tiny_skia::{Pixmap, Transform},
    usvg::{Options, Resolvers, Tree},
};

use crate::{faces, stamps::stamp};

/// How wide and high it is, in pixels: as sharp as the best screens show it.
const SIDE: u32 = 256;
/// The same in the units that it is drawn in here.
const UNITS: f32 = 96.0;

/// The portrait of somebody, as a PNG. A person has a photo, or the logo of
/// whom they write for, or what is drawn on their stamp. A machine has a logo or
/// no portrait. It fills its square, and is `cut` to the shape that it has in the
/// app where the system gives it none.
///
/// What nobody has looked for yet is looked for first, for as long as there is
/// `patience`.
pub fn portrait(store: &Store, sender: &Sender, cut: bool, patience: Duration) -> Result<Option<Vec<u8>>> {
    let Sender { address, machine } = sender;
    let until = Instant::now() + patience;
    let picture = |company| -> Result<Option<String>> {
        let known = faces::face(store, address, company)?;
        let left = until.saturating_duration_since(Instant::now());
        if !known.due || left.is_zero() {
            return Ok(known.picture);
        }
        // Without an answer it stays as it was.
        Ok(faces::look_for(store, address, company, left).unwrap_or(known.picture))
    };
    let photo = if *machine { None } else { picture(false)? };
    let inside = match photo.and_then(|photo| on_paper(&photo, true)) {
        Some(photo) => photo,
        None => match picture(true)?.and_then(|logo| on_paper(&logo, false)) {
            Some(logo) => logo,
            None if *machine => return Ok(None),
            None => drawn(address),
        },
    };
    let corner = if *machine { 0.28 * UNITS } else { UNITS / 2.0 };
    let shape = format!(r#"<clipPath id="c"><rect width="{UNITS}" height="{UNITS}" rx="{corner}"/></clipPath>"#);
    let whole = if cut { format!(r##"{shape}<g clip-path="url(#c)">{inside}</g>"##) } else { inside };
    Ok(draw(&whole, SIDE).and_then(|portrait| portrait.encode_png().ok()))
}

/// A picture at a `data:` address on white paper, if it can be shown: a photo
/// fills that, and a logo fits in it. One that has no ground of its own was made
/// for a page, and stays clear of the corners, which a round frame takes away.
fn on_paper(address: &str, photo: bool) -> Option<String> {
    let fits = if photo { "slice" } else { "meet" };
    let picture =
        format!(r#"<image width="{UNITS}" height="{UNITS}" preserveAspectRatio="xMidYMid {fits}" href="{address}"/>"#);
    let tried = draw(&picture, 32)?;
    if tried.pixels().iter().all(|it| it.alpha() == 0) {
        return None;
    }
    let bare = !photo && tried.pixels()[0].alpha() < u8::MAX;
    let (at, scale) = if bare { (0.16 * UNITS, 0.68) } else { (0.0, 1.0) };
    Some(format!(
        r##"<path fill="#fff" d="M0 0h96v96H0Z"/><g transform="translate({at} {at}) scale({scale})">{picture}</g>"##
    ))
}

/// What is on the stamp that they write with, as large as the square.
fn drawn(address: &str) -> String {
    let stamp = stamp(address);
    let paper = stamp.inks[4];
    format!(
        r#"<svg width="{UNITS}" height="{UNITS}" viewBox="16.5 11 87 87"><path fill="{paper}" d="M10 10h100v100H10Z"/>{}</svg>"#,
        stamp.picture
    )
}

/// Draws what stands in an SVG.
fn draw(inside: &str, side: u32) -> Option<Pixmap> {
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{UNITS}" height="{UNITS}">{inside}</svg>"#);
    let tree = Tree::from_str(&svg, &Options::default(), &Resolvers::default()).ok()?;
    let mut drawn = Pixmap::new(side, side)?;
    let scale = side as f32 / UNITS;
    render(&tree, Transform::from_scale(scale, scale), &mut drawn.as_mut());
    Some(drawn)
}

#[cfg(test)]
mod tests {
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    use super::*;

    const RED: [u8; 4] = [255, 0, 0, 255];
    const WHITE: [u8; 4] = [255; 4];

    struct Studio {
        store: Store,
        _dir: tempfile::TempDir,
    }

    impl Studio {
        fn new() -> Studio {
            let dir = tempfile::tempdir().unwrap();
            Studio { store: Store::open(dir.path()).unwrap(), _dir: dir }
        }

        fn portrait(&self, address: &str, machine: bool, cut: bool) -> Option<Pixmap> {
            let sender = Sender { address: address.into(), machine };
            let png = portrait(&self.store, &sender, cut, Duration::ZERO).unwrap()?;
            Some(Pixmap::decode_png(&png).unwrap())
        }

        fn hang(&self, address: &str, inside: &str) {
            crate::choose_face(&self.store, address, Some(svg(inside).as_bytes())).unwrap();
        }
    }

    fn svg(inside: &str) -> String {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">{inside}</svg>"#)
    }

    /// The colour at a place, which is given in parts of the whole.
    fn at(portrait: &Pixmap, x: f32, y: f32) -> [u8; 4] {
        let place = |part: f32| ((SIDE - 1) as f32 * part) as u32;
        let it = portrait.pixel(place(x), place(y)).unwrap();
        [it.red(), it.green(), it.blue(), it.alpha()]
    }

    #[test]
    fn everybody_has_a_portrait_but_a_machine_without_a_logo() {
        let studio = Studio::new();
        let lin = studio.portrait("lin.wei@example.com", false, false).unwrap();
        assert_eq!((lin.width(), at(&lin, 0.0, 0.0)[3]), (SIDE, 255));
        assert_eq!(studio.portrait("lin.wei@example.com", false, false).unwrap(), lin);
        assert_ne!(studio.portrait("amara@example.com", false, false).unwrap(), lin);
        assert!(studio.portrait("news@example.com", true, false).is_none());
    }

    #[test]
    fn it_has_the_shape_it_has_in_the_app_where_the_system_gives_it_none() {
        let studio = Studio::new();
        studio.hang("lin.wei@example.com", r##"<path fill="#f00" d="M0 0h10v10H0Z"/>"##);
        let shape = |machine, cut| {
            let it = studio.portrait("lin.wei@example.com", machine, cut).unwrap();
            [(0.0, 0.0), (0.12, 0.12), (0.5, 0.5)].map(|(x, y)| at(&it, x, y)[3])
        };
        assert_eq!(shape(false, false), [255; 3]);
        assert_eq!(shape(false, true), [0, 0, 255], "a person is round");
        assert_eq!(shape(true, true), [0, 255, 255], "a machine has the corners of an app");
    }

    #[test]
    fn a_logo_without_a_ground_stays_clear_of_the_corners() {
        let logo = |inside: &str| {
            let address = format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg(inside)));
            let drawn = draw(&on_paper(&address, false)?, SIDE)?;
            Some([(0.02, 0.5), (0.3, 0.5)].map(|(x, y)| at(&drawn, x, y)))
        };
        assert_eq!(logo(r##"<path fill="#f00" d="M0 0h10v10H0Z"/>"##), Some([RED, RED]));
        assert_eq!(logo(r##"<path fill="#f00" d="M0 2h10v6H0Z"/>"##), Some([WHITE, RED]));
        assert_eq!(logo(""), None);
    }
}
