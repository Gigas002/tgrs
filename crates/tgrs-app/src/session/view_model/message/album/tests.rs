use super::*;

const ROOM: Room = Room {
    widest: 340.0,
    bubble: 340.0,
    gap: GAP,
};

/// The left, top, width and height of each of `tiles`.
pub(super) fn spots(tiles: &Tiles) -> Vec<[f32; 4]> {
    let tiles = tiles.tiles.iter();
    let spots = tiles.map(|tile| [tile.left, tile.top, tile.width, tile.height]);
    spots.collect()
}

#[test]
fn all_pictures_have_a_place_in_the_width_there_is() {
    for look in [Albums::Rows, Albums::Mosaic] {
        for count in 1..=14 {
            let sizes: Vec<_> = (0..count).map(|at| (800 + at * 50, 600)).collect();
            for bubble in [340.0, 200.0, 90.0] {
                let tiles = tiles(&sizes, look, Room { bubble, ..ROOM });
                assert_eq!(tiles.tiles.len(), sizes.len());
                assert!(tiles.size.0 <= bubble + 1.0, "{look:?} {count}: {tiles:?}");
                for (at, one) in tiles.tiles.iter().enumerate() {
                    assert!(one.width >= 1.0 && one.height >= 1.0, "{one:?}");
                    // None is over another
                    for other in &tiles.tiles[at + 1..] {
                        let beside = one.left + one.width < other.left + 0.01;
                        let over = one.top + one.height < other.top + 0.01;
                        assert!(beside || over, "{look:?} {count}: {one:?} {other:?}");
                    }
                }
            }
        }
    }
    assert_eq!(tiles(&[], Albums::Rows, ROOM), Tiles::default());
    assert_eq!(tiles(&[], Albums::Mosaic, ROOM), Tiles::default());
}

#[test]
fn rows_are_as_wide_as_the_bubble() {
    // One over two
    let three = [(1200, 800), (800, 800), (800, 800)];
    let whole = tiles(&three, Albums::Rows, ROOM);
    let [first, second, third] = spots(&whole)[..] else {
        panic!("{whole:?}");
    };
    assert_eq!((first[2], whole.size.0), (340.0, 340.0));
    assert_eq!((second[1], second[2]), (first[3] + GAP, 168.5));
    assert_eq!((third[0], third[1]), (168.5 + GAP, second[1]));
    // Lower in a narrow window, with the same gaps
    let room = Room {
        bubble: 170.0,
        ..ROOM
    };
    let half = spots(&tiles(&three, Albums::Rows, room));
    assert_eq!((half[0][2], half[0][3]), (170.0, first[3] / 2.0));
    assert_eq!(half[2][0], half[1][2] + GAP);
}

#[test]
fn only_the_outer_corners_of_an_album_are_round() {
    let three = [(1200, 800), (800, 800), (800, 800)];
    let corners = |sizes: &[(i32, i32)]| {
        let tiles = tiles(sizes, Albums::Rows, ROOM).tiles.into_iter();
        let corners = tiles.map(|tile| tile.corners([1, 2, 3, 4], 0));
        corners.collect::<Vec<_>>()
    };
    let [first, second, third] = corners(&three)[..] else {
        panic!("not three");
    };
    assert_eq!(first, [1, 2, 0, 0]);
    assert_eq!((second, third), ([0, 0, 0, 4], [0, 0, 3, 0]));
    assert_eq!(corners(&three[..1]), [[1, 2, 3, 4]]);
}
