use super::*;
use qbittorrent::File;

fn files(paths: &[&str]) -> Vec<File> {
    paths
        .iter()
        .map(|path| File {
            path: (*path).into(),
            length: 100,
        })
        .collect()
}

#[test]
fn movie_requires_one_main_video() {
    let movie = files(&[
        "Film/Sample/test.mkv",
        "Film/Film.MP4",
        "Film/Extras/short.mkv",
        "Film/cover.jpg",
    ]);
    assert_eq!(selection::indices(&movie, &Wanted::Movie).unwrap(), [1]);
    for paths in [&["Film.mkv", "Film.avi"], &["S01E01.mp4", "sample.mkv"]] {
        assert!(matches!(
            selection::indices(&files(paths), &Wanted::Movie),
            Err(Error::Movie)
        ));
    }
}

#[test]
fn selects_just_the_requested_episodes_from_a_series_pack() {
    let pack = files(&[
        "Show.S01E01.mkv",
        "Show.s02e02.sample.mkv",
        "Show.S02E02.mkv",
        "Show.s02e01.mp4",
        "Show.S02E03.mkv",
    ]);
    let wanted = BTreeSet::from([
        Episode {
            season: 2,
            number: 1,
        },
        Episode {
            season: 2,
            number: 2,
        },
    ]);
    assert_eq!(
        selection::indices(&pack, &Wanted::Episodes(&wanted)).unwrap(),
        [3, 2]
    );
}

#[test]
fn rejects_unknown_duplicate_and_combined_episodes() {
    let key = Episode {
        season: 1,
        number: 1,
    };
    let wanted = BTreeSet::from([key]);
    for pack in [
        &["S01E02.mkv", "sample.mkv"],
        &["S01E01.mkv", "S01E01.mp4"],
        &["S01E01E02.mkv", "S01E01-02.mkv"],
    ] {
        assert!(
            matches!(selection::indices(&files(pack),&Wanted::Episodes(&wanted)),Err(Error::Coverage(missing)) if missing==key)
        );
    }
}
