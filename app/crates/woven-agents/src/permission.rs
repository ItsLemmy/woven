use crate::bc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Camera,
    CameraPanTiltZoom,
    Microphone,
    Location,
    ClipboardRead,
    ClipboardWrite,
    ScreenCapture,
    Notifications,
    FilePicker,
    Midi,
    LocalFonts,
    WindowManagement,
    IdleDetection,
    Sensors,
    LocalNetwork,
    CapturedSurfaceControl,
    SpeakerSelection,
    KeyboardLock,
    PointerLock,
    AutomaticFullscreen,
    Vr,
    Ar,
    HandTracking,
    WebAppInstallation,
    Nfc,
    SmartCard,
    WebPrinting,
    FileHandle,
    ColorPicker,
    Print,
    ClientCertificate,
    Cast,
    ExtensionInstall,
    FederatedSignIn,
    Share,
    AppInstall,
    DigitalIdentity,
    Other,
    LeftAsToday,
}

impl Kind {
    pub const ALL: [Kind; 39] = [
        Kind::Camera,
        Kind::CameraPanTiltZoom,
        Kind::Microphone,
        Kind::Location,
        Kind::ClipboardRead,
        Kind::ClipboardWrite,
        Kind::ScreenCapture,
        Kind::Notifications,
        Kind::FilePicker,
        Kind::Midi,
        Kind::LocalFonts,
        Kind::WindowManagement,
        Kind::IdleDetection,
        Kind::Sensors,
        Kind::LocalNetwork,
        Kind::CapturedSurfaceControl,
        Kind::SpeakerSelection,
        Kind::KeyboardLock,
        Kind::PointerLock,
        Kind::AutomaticFullscreen,
        Kind::Vr,
        Kind::Ar,
        Kind::HandTracking,
        Kind::WebAppInstallation,
        Kind::Nfc,
        Kind::SmartCard,
        Kind::WebPrinting,
        Kind::FileHandle,
        Kind::ColorPicker,
        Kind::Print,
        Kind::ClientCertificate,
        Kind::Cast,
        Kind::ExtensionInstall,
        Kind::FederatedSignIn,
        Kind::Share,
        Kind::AppInstall,
        Kind::DigitalIdentity,
        Kind::Other,
        Kind::LeftAsToday,
    ];

    pub fn from_core(kind: i32) -> Kind {
        usize::try_from(kind)
            .ok()
            .and_then(|at| Kind::ALL.get(at).copied())
            .unwrap_or(Kind::Other)
    }

    fn call(self) -> bool {
        matches!(self, Kind::Camera | Kind::Microphone)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tab {
    pub agents: bool,
    pub held: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Handed {
    pub handed: bool,
    pub on_given_origin: bool,
    pub users_press: bool,
    pub camera: bool,
    pub microphone: bool,
    pub call_document: bool,
}

impl Handed {
    fn users(&self, tab: Tab) -> bool {
        tab.held && self.handed && self.on_given_origin && self.users_press
    }
}

pub fn refuses(kind: Kind, tab: Tab) -> bool {
    match kind {
        Kind::LeftAsToday => false,
        Kind::ClipboardWrite
        | Kind::Print
        | Kind::ClientCertificate
        | Kind::Cast
        | Kind::ExtensionInstall
        | Kind::FederatedSignIn
        | Kind::Share
        | Kind::AppInstall
        | Kind::DigitalIdentity => tab.agents && !tab.held,
        _ => tab.agents,
    }
}

pub fn refuses_ask(kind: Kind, tab: Tab, handed: Handed) -> bool {
    refuses(kind, tab) && !(kind.call() && handed.users(tab))
}

pub fn refuses_status(kind: Kind, tab: Tab, handed: Handed) -> bool {
    let kept =
        (kind == Kind::Camera && handed.camera) || (kind == Kind::Microphone && handed.microphone);
    refuses_ask(kind, tab, handed)
        && !(kept && handed.handed && handed.on_given_origin && handed.call_document)
}

pub fn users_hold_entry(cancelled_question: bool, kind: Kind, tab: Tab, handed: Handed) -> bool {
    cancelled_question && kind.call() && tab.agents && handed.users(tab)
}

pub fn refuses_file_handle(site_storage: bool, tab: Tab) -> bool {
    !site_storage && refuses(Kind::FileHandle, tab)
}

pub fn refuses_client_certificate(any_to_offer: bool, tab: Tab) -> bool {
    any_to_offer && refuses(Kind::ClientCertificate, tab)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    No,
    Cancelled,
    Dropped,
}

pub fn takes_request(link_handler_offer: bool, tab: Tab) -> Taken {
    match (tab.agents, link_handler_offer) {
        (false, _) => Taken::No,
        (true, true) => Taken::Dropped,
        (true, false) => Taken::Cancelled,
    }
}

pub fn refuses_page_popup(tab: Tab, users_press: bool) -> bool {
    tab.agents && !tab.held && !users_press
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadQuestion {
    UsersSaveAs,
    UsersSetting,
    PlaceUnusable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadAnswer {
    Left,
    GoesOn,
    Cancelled,
}

pub fn download(question: DownloadQuestion, tab: Tab) -> DownloadAnswer {
    if !tab.agents || tab.held {
        return DownloadAnswer::Left;
    }
    match question {
        DownloadQuestion::UsersSaveAs => DownloadAnswer::Left,
        DownloadQuestion::UsersSetting => DownloadAnswer::GoesOn,
        DownloadQuestion::PlaceUnusable => DownloadAnswer::Cancelled,
    }
}

pub fn answer(question: i32, kind: i32, facts: u32) -> i32 {
    let has = |fact: u32| facts & fact != 0;
    let tab = Tab {
        agents: has(bc::BC_AGENT_PERMISSION_FACT_AGENTS),
        held: has(bc::BC_AGENT_PERMISSION_FACT_HELD),
    };
    let handed = Handed {
        handed: has(bc::BC_AGENT_PERMISSION_FACT_HANDED),
        on_given_origin: has(bc::BC_AGENT_PERMISSION_FACT_ON_GIVEN_ORIGIN),
        users_press: has(bc::BC_AGENT_PERMISSION_FACT_USERS_PRESS),
        camera: has(bc::BC_AGENT_PERMISSION_FACT_CAMERA),
        microphone: has(bc::BC_AGENT_PERMISSION_FACT_MICROPHONE),
        call_document: has(bc::BC_AGENT_PERMISSION_FACT_CALL_DOCUMENT),
    };
    let kind = Kind::from_core(kind);
    let is = |known: bc::bc_agent_permission_question| question == known as i32;
    match question {
        _ if is(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_REFUSES) => {
            refuses(kind, tab) as i32
        }
        _ if is(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_REFUSES_ASK) => {
            refuses_ask(kind, tab, handed) as i32
        }
        _ if is(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_REFUSES_STATUS) => {
            refuses_status(kind, tab, handed) as i32
        }
        _ if is(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_USERS_HOLD_ENTRY) => {
            let cancelled = has(bc::BC_AGENT_PERMISSION_FACT_CANCELLED_QUESTION);
            users_hold_entry(cancelled, kind, tab, handed) as i32
        }
        _ if is(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_REFUSES_FILE_HANDLE) => {
            refuses_file_handle(has(bc::BC_AGENT_PERMISSION_FACT_SITE_STORAGE), tab) as i32
        }
        _ if is(
            bc::bc_agent_permission_question_BC_AGENT_PERMISSION_REFUSES_CLIENT_CERTIFICATE,
        ) =>
        {
            refuses_client_certificate(has(bc::BC_AGENT_PERMISSION_FACT_ANY_TO_OFFER), tab) as i32
        }
        _ if is(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_TAKES_REQUEST) => {
            let taken = takes_request(has(bc::BC_AGENT_PERMISSION_FACT_LINK_HANDLER_OFFER), tab);
            (match taken {
                Taken::No => bc::bc_agent_permission_taken_BC_AGENT_PERMISSION_TAKEN_NO,
                Taken::Cancelled => {
                    bc::bc_agent_permission_taken_BC_AGENT_PERMISSION_TAKEN_CANCELLED
                }
                Taken::Dropped => bc::bc_agent_permission_taken_BC_AGENT_PERMISSION_TAKEN_DROPPED,
            }) as i32
        }
        _ if is(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_REFUSES_PAGE_POPUP) => {
            refuses_page_popup(tab, handed.users_press) as i32
        }
        _ if is(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_DOWNLOAD_QUESTION) => {
            let question = if has(bc::BC_AGENT_PERMISSION_FACT_USERS_SAVE_AS) {
                DownloadQuestion::UsersSaveAs
            } else if has(bc::BC_AGENT_PERMISSION_FACT_USERS_SETTING) {
                DownloadQuestion::UsersSetting
            } else {
                DownloadQuestion::PlaceUnusable
            };
            (match download(question, tab) {
                DownloadAnswer::Left => {
                    bc::bc_agent_permission_download_BC_AGENT_PERMISSION_DOWNLOAD_LEFT
                }
                DownloadAnswer::GoesOn => {
                    bc::bc_agent_permission_download_BC_AGENT_PERMISSION_DOWNLOAD_GOES_ON
                }
                DownloadAnswer::Cancelled => {
                    bc::bc_agent_permission_download_BC_AGENT_PERMISSION_DOWNLOAD_CANCELLED
                }
            }) as i32
        }
        _ => tab.agents as i32,
    }
}

#[cfg(test)]
mod tests;
