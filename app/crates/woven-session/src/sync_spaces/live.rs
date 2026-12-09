pub type Row = u64;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Node {
    pub id: String,
    pub position: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveRow {
    pub row: Row,
    pub node: Option<Node>,
    pub folder: Row,
    pub is_folder: bool,
    pub is_today_folder: bool,
    pub tab: bool,
    pub name: String,
    pub icon: String,
    pub url: String,
    pub title: String,
    pub seen: i64,
    pub showing: bool,
    pub loaded: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveSpace {
    pub space: Row,
    pub node: Option<Node>,
    pub agent: bool,
    pub name: String,
    pub color: Option<u32>,
    pub icon: String,
    pub theme: String,
    pub touched: bool,
    pub favorites: usize,
    pub pinned: Vec<LiveRow>,
    pub today: Vec<LiveRow>,
    pub today_folders: Vec<LiveRow>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Handed {
    pub tab: Row,
    pub home: Row,
    pub pin: bool,
    pub node: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub spaces: Vec<LiveSpace>,
    pub handed: Vec<Handed>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewTab<'a> {
    pub url: &'a str,
    pub title: &'a str,
    pub name: &'a str,
    pub icon: &'a str,
    pub seen: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpaceFields<'a> {
    pub name: &'a str,
    pub color: Option<u32>,
    pub icon: &'a str,
    pub theme: &'a str,
}

pub trait Live {
    fn read(&mut self) -> Snapshot;

    fn put_space(&mut self, space: Row, fields: &SpaceFields) -> Row;
    fn set_node(&mut self, space: Row, row: Row, node: &Node);
    fn delete_space(&mut self, space: Row);
    fn delete_folder(&mut self, space: Row, folder: Row);
    fn close_tab(&mut self, tab: Row);
    fn move_to_space(&mut self, tab: Row, space: Row);
    fn add_folder(&mut self, space: Row, name: &str, icon: &str, folder: Row, at: usize) -> Row;
    fn add_today_folder(&mut self, space: Row, name: &str, icon: &str, tabs: &[Row]) -> Row;
    fn put_folder(&mut self, space: Row, folder: Row, name: &str, icon: &str);
    fn add_tab(&mut self, space: Row, pinned: bool, folder: Row, at: usize, tab: &NewTab) -> Row;
    fn move_row(&mut self, space: Row, row: Row, pinned: bool, folder: Row, at: usize, url: &str);
    fn set_pinned_url(&mut self, space: Row, tab: Row, url: &str);
    fn repoint(&mut self, tab: Row, url: &str, title: &str);
    fn see(&mut self, tab: Row, seen: i64);

    fn here(&mut self) -> String;
    fn ours(&mut self, device: &str) -> bool;
    fn account_devices(&mut self) -> Vec<String>;
    fn in_use(&mut self) -> bool;
    fn checked(&self) -> bool;
    fn log(&mut self, line: &str);
}
