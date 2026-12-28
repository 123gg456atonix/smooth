//! What Steam writes down on this computer: the games, how far a download is, the favourites, the user's own status.
use crate::feeds::vdf;
use serde_json::Value;

/// A game in a library, installed or on its way there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    /// The number Steam knows it by.
    pub id: String,
    pub name: String,
    /// It can be played, even while an update is on its way.
    pub installed: bool,
    pub favourite: bool,
    pub load: Option<Load>,
}

/// A download or an update that is not done yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    /// How much of the present step is done, 0–1.
    pub part: f32,
    pub step: Step,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Download,
    /// Everything is here and is being put in its place.
    Install,
    Paused,
}

/// What the user shows to friends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Offline,
    Online,
    Busy,
    Away,
    Invisible,
}

/// Everything the island and its panel need.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    /// The program itself; empty when Steam is not on this computer.
    pub exe: String,
    pub games: Vec<Game>,
    pub status: Option<Status>,
}

// Bits of `StateFlags`.
const INSTALLED: u64 = 4;
const RUNNING: u64 = 1 << 8;
const PAUSED: u64 = 1 << 9;
const STARTED: u64 = 1 << 10;

/// Reads one `appmanifest_….acf`.
pub fn game(text: &str) -> Option<Game> {
    let first = |k: &str| vdf(text, k).first().copied();
    let number = |k: &str| first(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let (id, name) = (first("appid")?, first("name")?);
    // What several games share is no game.
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) || name.starts_with("Steamworks") {
        return None;
    }
    let flags = number("StateFlags");
    let part = |done: u64, all: u64| if all > 0 { (done as f64 / all as f64).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let (down, all) = (number("BytesDownloaded"), number("BytesToDownload"));
    let load = (flags & (RUNNING | PAUSED | STARTED) != 0).then(|| {
        if flags & PAUSED != 0 {
            Load { part: part(down, all), step: Step::Paused }
        } else if all > 0 && down >= all {
            Load { part: part(number("BytesStaged"), number("BytesToStage")), step: Step::Install }
        } else {
            Load { part: part(down, all), step: Step::Download }
        }
    });
    Some(Game { id: id.into(), name: name.into(), installed: flags & INSTALLED != 0, favourite: false, load })
}

/// The numbers of the games marked as favourites, from `cloud-storage-namespace-1.json`.
pub fn favourites(json: &str) -> Vec<String> {
    let all: Value = serde_json::from_str(json).unwrap_or_default();
    let entry = all.as_array().into_iter().flatten().filter_map(|e| e.get(1)).find(|e| e["key"] == "user-collections.favorite" && e["is_deleted"] != true);
    let list: Value = entry.and_then(|e| serde_json::from_str(e["value"].as_str()?).ok()).unwrap_or_default();
    list["added"].as_array().into_iter().flatten().filter_map(|n| n.as_u64()).map(|n| n.to_string()).collect()
}

/// The status the user chose, from `localconfig.vdf`.
pub fn status(text: &str, account: u32) -> Option<Status> {
    let line = text.lines().find(|l| l.contains(&format!("\"FriendStoreLocalPrefs_{account}\"")))?;
    let digits: String = line.split("ePersonaState").nth(1)?.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    Some(match digits.parse::<u32>().ok()? {
        0 => Status::Offline,
        // Looking to trade or to play counts as being there.
        1 | 5 | 6 => Status::Online,
        2 => Status::Busy,
        3 | 4 => Status::Away,
        7 => Status::Invisible,
        _ => return None,
    })
}

/// How well a file in Steam's cache serves as an upright cover; the lowest is the best.
pub fn cover(file: &str) -> Option<u8> {
    let f = file.to_lowercase();
    if !(f.ends_with(".jpg") || f.ends_with(".png")) {
        return None;
    }
    ["library_capsule", "library_600x900", "library_header", "header"].iter().position(|p| f.starts_with(p)).map(|i| i as u8)
}

/// The games in the order they are shown: as the user arranged them, then favourites, then the rest by name.
pub fn arranged<'a>(games: &'a [Game], order: &[String], favourites_only: bool) -> Vec<&'a Game> {
    // What is on its way is shown in any case: it is what the island is telling about.
    let mut v: Vec<_> = games.iter().filter(|g| !favourites_only || g.favourite || g.load.is_some()).collect();
    let name = |g: &Game| g.name.chars().flat_map(|c| crate::search::fold(c).to_lowercase()).collect::<String>();
    v.sort_by_cached_key(|g| (order.iter().position(|o| *o == g.id).unwrap_or(usize::MAX), !g.favourite, name(g)));
    v
}

/// The download the island tells about: one that moves rather than one that waits, and the furthest of those.
pub fn current(games: &[Game]) -> Option<(&Game, Load)> {
    games.iter().filter_map(|g| Some((g, g.load?))).min_by(|a, b| (a.1.step == Step::Paused).cmp(&(b.1.step == Step::Paused)).then(b.1.step.cmp(&a.1.step)).then(b.1.part.total_cmp(&a.1.part)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn manifest(flags: u64, down: (u64, u64), stage: (u64, u64)) -> String {
        format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"10\"\n\t\"name\"\t\t\"Hill Climb\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"BytesToDownload\"\t\t\"{}\"\n\t\"BytesDownloaded\"\t\t\"{}\"\n\t\"BytesToStage\"\t\t\"{}\"\n\t\"BytesStaged\"\t\t\"{}\"\n}}",
            down.1, down.0, stage.1, stage.0
        )
    }
    #[test]
    fn a_download_goes_through_its_steps() {
        let g = |f, d, s| game(&manifest(f, d, s)).unwrap();
        let done = g(4, (90, 90), (200, 200));
        assert_eq!((done.name.as_str(), done.installed, done.load), ("Hill Climb", true, None));
        assert_eq!(g(1026, (25, 100), (10, 200)).load, Some(Load { part: 0.25, step: Step::Download }));
        assert!(!g(1026, (25, 100), (10, 200)).installed);
        // An update to a game that can still be played.
        assert!(g(4 | 2 | 256 | 1024, (0, 0), (0, 0)).installed);
        assert_eq!(g(1026, (100, 100), (150, 200)).load, Some(Load { part: 0.75, step: Step::Install }));
        assert_eq!(g(2 | 512, (50, 100), (0, 200)).load, Some(Load { part: 0.5, step: Step::Paused }));
        assert_eq!(g(6, (0, 100), (0, 200)).load, None, "an update that has not begun");
    }
    #[test]
    fn what_is_no_game_is_left_out() {
        assert_eq!(game("\"appid\" \"228980\"\n\"name\" \"Steamworks Common Redistributables\""), None);
        assert_eq!(game("\"appid\" \"..\\x\"\n\"name\" \"Odd\""), None);
        assert_eq!(game(""), None);
    }
    #[test]
    fn reads_favourites() {
        let j = r#"[["user-collections.hidden",{"key":"user-collections.hidden","value":"{\"added\":[7]}"}],
            ["user-collections.favorite",{"key":"user-collections.favorite","timestamp":1,"value":"{\"id\":\"favorite\",\"added\":[620,10],\"removed\":[]}"}]]"#;
        assert_eq!(favourites(j), ["620", "10"]);
        assert!(favourites(&j.replace("\"timestamp\":1", "\"is_deleted\":true")).is_empty());
        assert!(favourites("").is_empty() && favourites("[[1],2]").is_empty());
    }
    #[test]
    fn reads_the_own_status() {
        let t = "\t\"FriendStoreLocalPrefs_5\"\t\t\"{\\\"ePersonaState\\\":7,\\\"strNonFriendsAllowedToMsg\\\":\\\"\\\"}\"";
        assert_eq!(status(t, 5), Some(Status::Invisible));
        assert_eq!(status(&t.replace(":7", ":3"), 5), Some(Status::Away));
        assert_eq!(status(t, 6), None, "somebody else's");
        assert_eq!(status(&t.replace(":7", ":99"), 5), None);
    }
    #[test]
    fn upright_covers_come_first() {
        let mut v = ["library_hero.jpg", "header.jpg", "logo.png", "library_600x900.jpg", "library_capsule_polish.jpg", "library_capsule.txt"];
        v.sort_by_key(|f| cover(f).unwrap_or(99));
        assert_eq!(v[..3], ["library_capsule_polish.jpg", "library_600x900.jpg", "header.jpg"]);
        assert_eq!(cover("library_hero_blur.jpg"), None);
    }
    #[test]
    fn the_order_of_the_user_comes_first() {
        let g = |id: &str, name: &str, favourite| Game { id: id.into(), name: name.into(), installed: true, favourite, load: None };
        let mut all = vec![g("1", "Zoo", false), g("2", "Érable", false), g("3", "Maze", true), g("4", "Fox", false)];
        let ids = |v: Vec<&Game>| v.iter().map(|g| g.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(arranged(&all, &[], false)), ["3", "2", "4", "1"]);
        assert_eq!(ids(arranged(&all, &["1".into(), "9".into(), "4".into()], false)), ["1", "4", "3", "2"]);
        assert_eq!(ids(arranged(&all, &[], true)), ["3"]);
        all[3].load = Some(Load { part: 0.1, step: Step::Download });
        assert_eq!(ids(arranged(&all, &[], true)), ["3", "4"], "a download is not hidden");
    }
    #[test]
    fn the_island_tells_about_what_moves() {
        let g = |id: &str, part, step| Game { id: id.into(), load: Some(Load { part, step }), ..Default::default() };
        let v = [g("1", 0.9, Step::Paused), g("2", 0.2, Step::Download), g("3", 0.4, Step::Download), Game::default()];
        assert_eq!(current(&v).unwrap().0.id, "3");
        assert_eq!(current(&v[..1]).unwrap().0.id, "1");
        assert!(current(&v[3..]).is_none());
    }
}
