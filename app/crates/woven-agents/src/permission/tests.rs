use super::*;

const USERS: Tab = Tab {
    agents: false,
    held: false,
};
const AGENTS: Tab = Tab {
    agents: true,
    held: false,
};
const HELD: Tab = Tab {
    agents: true,
    held: true,
};
const TABS: [Tab; 3] = [USERS, AGENTS, HELD];

const TAKEN_OVER: Handed = Handed {
    handed: true,
    on_given_origin: true,
    users_press: true,
    camera: false,
    microphone: false,
    call_document: false,
};

const IN_A_CALL: Handed = Handed {
    handed: true,
    on_given_origin: true,
    users_press: false,
    camera: true,
    microphone: true,
    call_document: true,
};

const QUESTIONS: [DownloadQuestion; 3] = [
    DownloadQuestion::UsersSaveAs,
    DownloadQuestion::UsersSetting,
    DownloadQuestion::PlaceUnusable,
];

fn handed_of(bits: u32) -> Handed {
    Handed {
        handed: bits & 1 != 0,
        on_given_origin: bits & 2 != 0,
        users_press: bits & 4 != 0,
        camera: bits & 8 != 0,
        microphone: bits & 16 != 0,
        call_document: bits & 32 != 0,
    }
}

fn every_state(mut each: impl FnMut(Tab, Handed)) {
    for tab in TABS {
        for bits in 0..64 {
            each(tab, handed_of(bits));
        }
    }
}

fn users_own_call(kind: Kind, tab: Tab, handed: Handed) -> bool {
    kind.call()
        && tab.agents
        && tab.held
        && handed.handed
        && handed.on_given_origin
        && handed.users_press
}

fn call_handed_over(kind: Kind, tab: Tab, handed: Handed) -> bool {
    tab.agents
        && handed.handed
        && handed.on_given_origin
        && handed.call_document
        && ((kind == Kind::Camera && handed.camera)
            || (kind == Kind::Microphone && handed.microphone))
}

const HELD_KEEPS: [Kind; 9] = [
    Kind::ClipboardWrite,
    Kind::Print,
    Kind::ClientCertificate,
    Kind::Cast,
    Kind::ExtensionInstall,
    Kind::FederatedSignIn,
    Kind::Share,
    Kind::AppInstall,
    Kind::DigitalIdentity,
];

#[test]
fn the_kinds_keep_the_cores_order() {
    let pairs = [
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_CAMERA,
            Kind::Camera,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_CAMERA_PAN_TILT_ZOOM,
            Kind::CameraPanTiltZoom,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_MICROPHONE,
            Kind::Microphone,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_LOCATION,
            Kind::Location,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_CLIPBOARD_READ,
            Kind::ClipboardRead,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_CLIPBOARD_WRITE,
            Kind::ClipboardWrite,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_SCREEN_CAPTURE,
            Kind::ScreenCapture,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_NOTIFICATIONS,
            Kind::Notifications,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_FILE_PICKER,
            Kind::FilePicker,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_MIDI,
            Kind::Midi,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_LOCAL_FONTS,
            Kind::LocalFonts,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_WINDOW_MANAGEMENT,
            Kind::WindowManagement,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_IDLE_DETECTION,
            Kind::IdleDetection,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_SENSORS,
            Kind::Sensors,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_LOCAL_NETWORK,
            Kind::LocalNetwork,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_CAPTURED_SURFACE_CONTROL,
            Kind::CapturedSurfaceControl,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_SPEAKER_SELECTION,
            Kind::SpeakerSelection,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_KEYBOARD_LOCK,
            Kind::KeyboardLock,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_POINTER_LOCK,
            Kind::PointerLock,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_AUTOMATIC_FULLSCREEN,
            Kind::AutomaticFullscreen,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_VR,
            Kind::Vr,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_AR,
            Kind::Ar,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_HAND_TRACKING,
            Kind::HandTracking,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_WEB_APP_INSTALLATION,
            Kind::WebAppInstallation,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_NFC,
            Kind::Nfc,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_SMART_CARD,
            Kind::SmartCard,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_WEB_PRINTING,
            Kind::WebPrinting,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_FILE_HANDLE,
            Kind::FileHandle,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_COLOR_PICKER,
            Kind::ColorPicker,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_PRINT,
            Kind::Print,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_CLIENT_CERTIFICATE,
            Kind::ClientCertificate,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_CAST,
            Kind::Cast,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_EXTENSION_INSTALL,
            Kind::ExtensionInstall,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_FEDERATED_SIGN_IN,
            Kind::FederatedSignIn,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_SHARE,
            Kind::Share,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_APP_INSTALL,
            Kind::AppInstall,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_DIGITAL_IDENTITY,
            Kind::DigitalIdentity,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_OTHER,
            Kind::Other,
        ),
        (
            bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_LEFT_AS_TODAY,
            Kind::LeftAsToday,
        ),
    ];
    assert_eq!(pairs.len(), Kind::ALL.len());
    for (core, kind) in pairs {
        assert_eq!(Kind::from_core(core as i32), kind);
    }
    assert_eq!(Kind::from_core(-1), Kind::Other);
    assert_eq!(Kind::from_core(Kind::ALL.len() as i32), Kind::Other);
}

#[test]
fn a_users_tab_is_refused_nothing() {
    for kind in Kind::ALL {
        assert!(!refuses(kind, USERS), "{kind:?}");
    }
}

#[test]
fn an_agents_space_is_refused_every_kind_but_those_left_as_today() {
    for kind in Kind::ALL {
        assert_eq!(refuses(kind, AGENTS), kind != Kind::LeftAsToday, "{kind:?}");
    }
}

#[test]
fn a_held_tab_is_refused_as_one_not_held_but_for_what_the_user_does_themselves() {
    for kind in Kind::ALL {
        if HELD_KEEPS.contains(&kind) {
            assert!(!refuses(kind, HELD), "{kind:?}");
        } else {
            assert_eq!(refuses(kind, HELD), refuses(kind, AGENTS), "{kind:?}");
        }
    }
}

#[test]
fn a_handed_tab_the_user_took_over_answers_its_camera_and_microphone_as_saved() {
    assert!(!refuses_ask(Kind::Camera, HELD, TAKEN_OVER));
    assert!(!refuses_ask(Kind::Microphone, HELD, TAKEN_OVER));
}

#[test]
fn an_ask_is_refused_as_ever_in_every_state_but_that_one() {
    every_state(|tab, handed| {
        for kind in Kind::ALL {
            let expected = !users_own_call(kind, tab, handed) && refuses(kind, tab);
            assert_eq!(
                refuses_ask(kind, tab, handed),
                expected,
                "{kind:?} {tab:?} {handed:?}"
            );
        }
    });
}

#[test]
fn a_handed_tab_not_taken_over_is_refused_the_camera_and_the_microphone() {
    let driven = Handed {
        handed: true,
        on_given_origin: true,
        ..Handed::default()
    };
    let elsewhere = Handed {
        handed: true,
        users_press: true,
        ..Handed::default()
    };
    let opened = Handed {
        on_given_origin: true,
        users_press: true,
        ..Handed::default()
    };
    for kind in [Kind::Camera, Kind::Microphone] {
        assert!(refuses_ask(kind, AGENTS, driven));
        assert!(refuses_ask(kind, HELD, driven));
        assert!(refuses_ask(kind, HELD, elsewhere));
        assert!(refuses_ask(kind, HELD, opened));
        assert!(refuses_ask(kind, HELD, Handed::default()));
    }
    assert!(!users_hold_entry(true, Kind::Camera, HELD, driven));
}

#[test]
fn no_other_kind_is_answered_as_saved_in_a_tab_the_user_took_over() {
    for kind in Kind::ALL.into_iter().filter(|kind| !kind.call()) {
        assert_eq!(
            refuses_ask(kind, HELD, TAKEN_OVER),
            refuses(kind, HELD),
            "{kind:?}"
        );
    }
    assert!(refuses_ask(Kind::CameraPanTiltZoom, HELD, TAKEN_OVER));
    assert!(refuses_ask(Kind::ScreenCapture, HELD, TAKEN_OVER));
}

#[test]
fn a_call_handed_over_has_its_camera_and_microphone_read_as_saved() {
    for tab in [AGENTS, HELD] {
        assert!(!refuses_status(Kind::Camera, tab, IN_A_CALL));
        assert!(!refuses_status(Kind::Microphone, tab, IN_A_CALL));
    }
}

#[test]
fn a_device_the_call_didnt_use_reads_as_refused() {
    let camera_only = Handed {
        microphone: false,
        ..IN_A_CALL
    };
    assert!(!refuses_status(Kind::Camera, AGENTS, camera_only));
    assert!(refuses_status(Kind::Microphone, AGENTS, camera_only));
    let microphone_only = Handed {
        camera: false,
        ..IN_A_CALL
    };
    assert!(refuses_status(Kind::Camera, AGENTS, microphone_only));
    assert!(!refuses_status(Kind::Microphone, AGENTS, microphone_only));
}

#[test]
fn a_call_reads_as_refused_off_its_origin_in_a_new_document_or_unhanded() {
    let elsewhere = Handed {
        on_given_origin: false,
        ..IN_A_CALL
    };
    let reloaded = Handed {
        call_document: false,
        ..IN_A_CALL
    };
    let opened = Handed {
        handed: false,
        ..IN_A_CALL
    };
    for tab in [AGENTS, HELD] {
        for handed in [elsewhere, reloaded, opened] {
            assert!(refuses_status(Kind::Camera, tab, handed), "{handed:?}");
            assert!(refuses_status(Kind::Microphone, tab, handed), "{handed:?}");
        }
    }
}

#[test]
fn the_status_reads_as_refused_as_ever_in_every_other_state() {
    every_state(|tab, handed| {
        for kind in Kind::ALL {
            let kept = users_own_call(kind, tab, handed) || call_handed_over(kind, tab, handed);
            let expected = !kept && refuses(kind, tab);
            assert_eq!(
                refuses_status(kind, tab, handed),
                expected,
                "{kind:?} {tab:?} {handed:?}"
            );
        }
    });
}

#[test]
fn a_call_handed_over_opens_no_ask() {
    every_state(|tab, handed| {
        let without = Handed {
            camera: false,
            microphone: false,
            call_document: false,
            ..handed
        };
        for kind in Kind::ALL {
            assert_eq!(
                refuses_ask(kind, tab, handed),
                refuses_ask(kind, tab, without)
            );
        }
    });
    assert!(refuses_ask(Kind::Camera, AGENTS, IN_A_CALL));
    assert!(refuses_ask(Kind::Microphone, AGENTS, IN_A_CALL));
}

#[test]
fn only_a_question_cancelled_in_the_users_own_call_is_the_users_holds_entry() {
    assert!(users_hold_entry(true, Kind::Camera, HELD, TAKEN_OVER));
    assert!(users_hold_entry(true, Kind::Microphone, HELD, TAKEN_OVER));
    assert!(!users_hold_entry(
        true,
        Kind::CameraPanTiltZoom,
        HELD,
        TAKEN_OVER
    ));
    assert!(!users_hold_entry(true, Kind::Other, HELD, TAKEN_OVER));
    every_state(|tab, handed| {
        for kind in Kind::ALL {
            assert!(!users_hold_entry(false, kind, tab, handed));
            assert_eq!(
                users_hold_entry(true, kind, tab, handed),
                users_own_call(kind, tab, handed),
                "{kind:?} {tab:?} {handed:?}"
            );
        }
    });
}

#[test]
fn a_handle_on_a_users_file_is_refused_in_an_agents_space_but_a_sites_own_storage_isnt() {
    assert!(!refuses_file_handle(false, USERS));
    assert!(!refuses_file_handle(true, USERS));
    assert!(refuses_file_handle(false, AGENTS));
    assert!(refuses_file_handle(false, HELD));
    assert!(!refuses_file_handle(true, AGENTS));
    assert!(!refuses_file_handle(true, HELD));
}

#[test]
fn the_color_picker_is_refused_in_an_agents_space_held_or_not() {
    assert!(!refuses(Kind::ColorPicker, USERS));
    assert!(refuses(Kind::ColorPicker, AGENTS));
    assert!(refuses(Kind::ColorPicker, HELD));
}

#[test]
fn what_the_user_does_themselves_is_refused_only_in_an_agents_space_not_held() {
    for kind in HELD_KEEPS {
        assert!(!refuses(kind, USERS), "{kind:?}");
        assert!(refuses(kind, AGENTS), "{kind:?}");
        assert!(!refuses(kind, HELD), "{kind:?}");
    }
}

#[test]
fn a_load_in_an_agents_space_that_asks_a_certificate_is_ended() {
    assert!(!refuses_client_certificate(true, USERS));
    assert!(refuses_client_certificate(true, AGENTS));
    assert!(!refuses_client_certificate(true, HELD));
    for tab in TABS {
        assert!(!refuses_client_certificate(false, tab));
    }
}

#[test]
fn a_page_in_an_agents_space_opens_no_popup_but_by_the_users_own_press() {
    assert!(!refuses_page_popup(USERS, false));
    assert!(refuses_page_popup(AGENTS, false));
    assert!(!refuses_page_popup(HELD, false));
    assert!(!refuses_page_popup(AGENTS, true));
}

#[test]
fn a_download_in_an_agents_space_goes_on_or_is_cancelled_but_the_users_save_as() {
    for question in QUESTIONS {
        assert_eq!(download(question, USERS), DownloadAnswer::Left);
        assert_eq!(download(question, HELD), DownloadAnswer::Left);
    }
    assert_eq!(
        download(DownloadQuestion::UsersSetting, AGENTS),
        DownloadAnswer::GoesOn
    );
    assert_eq!(
        download(DownloadQuestion::PlaceUnusable, AGENTS),
        DownloadAnswer::Cancelled
    );
    assert_eq!(
        download(DownloadQuestion::UsersSaveAs, AGENTS),
        DownloadAnswer::Left
    );
}

#[test]
fn no_state_of_a_tab_an_agent_has_lets_a_question_be_drawn() {
    assert_eq!(takes_request(false, USERS), Taken::No);
    assert_eq!(takes_request(true, USERS), Taken::No);
    for tab in [AGENTS, HELD] {
        assert_eq!(takes_request(false, tab), Taken::Cancelled);
        assert_eq!(takes_request(true, tab), Taken::Dropped);
    }
}

#[test]
fn every_answer_in_every_state_of_a_tab_keeps_the_agents_space_shut() {
    let mut checked = 0;
    for tab_bits in 0..4 {
        let tab = Tab {
            agents: tab_bits & 1 != 0,
            held: tab_bits & 2 != 0,
        };
        let unheld = Tab { held: false, ..tab };
        let shut = tab.agents && !tab.held;
        for bits in 0..64 {
            let handed = handed_of(bits);
            for kind in Kind::ALL {
                let state = format!("{kind:?} {tab_bits} {bits}");
                let refused = refuses(kind, tab);
                let ask = refuses_ask(kind, tab, handed);
                let status = refuses_status(kind, tab, handed);
                assert!(!status || ask, "{state}");
                assert!(!ask || refused, "{state}");
                assert!(!refused || refuses(kind, unheld), "{state}");
                if !tab.agents {
                    assert!(!(refused || ask || status), "{state}");
                }
                if shut {
                    assert_eq!(ask, kind != Kind::LeftAsToday, "{state}");
                    let kept = call_handed_over(kind, tab, handed);
                    assert_eq!(status, kind != Kind::LeftAsToday && !kept, "{state}");
                }
                if !kind.call() {
                    assert_eq!(ask, refused, "{state}");
                    assert_eq!(status, refused, "{state}");
                }
                checked += 1;
            }
        }
        assert_eq!(refuses_page_popup(tab, false), shut);
        assert!(!refuses_page_popup(tab, true));
        assert_eq!(refuses_file_handle(false, tab), tab.agents);
        assert!(!refuses_file_handle(true, tab));
        assert_eq!(refuses_client_certificate(true, tab), shut);
        for question in QUESTIONS {
            assert_eq!(
                download(question, tab) != DownloadAnswer::Left,
                shut && question != DownloadQuestion::UsersSaveAs
            );
        }
        for offer in [false, true] {
            assert_eq!(takes_request(offer, tab) == Taken::No, !tab.agents);
        }
    }
    assert_eq!(checked, 4 * 64 * Kind::ALL.len());
}

#[test]
fn the_cores_question_reads_its_facts() {
    let agents = bc::BC_AGENT_PERMISSION_FACT_AGENTS;
    let held = bc::BC_AGENT_PERMISSION_FACT_HELD;
    let q = |question: u32| question as i32;
    let camera = bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_CAMERA as i32;
    let print = bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_PRINT as i32;
    let other = bc::bc_agent_permission_kind_BC_AGENT_PERMISSION_OTHER as i32;
    let refuses = q(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_REFUSES);
    assert_eq!(answer(refuses, print, 0), 0);
    assert_eq!(answer(refuses, print, agents), 1);
    assert_eq!(answer(refuses, print, agents | held), 0);

    let taken_over = agents
        | held
        | bc::BC_AGENT_PERMISSION_FACT_HANDED
        | bc::BC_AGENT_PERMISSION_FACT_ON_GIVEN_ORIGIN
        | bc::BC_AGENT_PERMISSION_FACT_USERS_PRESS;
    let ask = q(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_REFUSES_ASK);
    assert_eq!(answer(ask, camera, agents | held), 1);
    assert_eq!(answer(ask, camera, taken_over), 0);
    let entry = q(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_USERS_HOLD_ENTRY);
    assert_eq!(answer(entry, camera, taken_over), 0);
    let cancelled = taken_over | bc::BC_AGENT_PERMISSION_FACT_CANCELLED_QUESTION;
    assert_eq!(answer(entry, camera, cancelled), 1);

    let in_a_call = agents
        | bc::BC_AGENT_PERMISSION_FACT_HANDED
        | bc::BC_AGENT_PERMISSION_FACT_ON_GIVEN_ORIGIN
        | bc::BC_AGENT_PERMISSION_FACT_CAMERA
        | bc::BC_AGENT_PERMISSION_FACT_CALL_DOCUMENT;
    let status = q(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_REFUSES_STATUS);
    assert_eq!(answer(status, camera, in_a_call), 0);
    assert_eq!(answer(status, camera, agents), 1);

    let handle = q(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_REFUSES_FILE_HANDLE);
    assert_eq!(answer(handle, other, agents), 1);
    assert_eq!(
        answer(
            handle,
            other,
            agents | bc::BC_AGENT_PERMISSION_FACT_SITE_STORAGE
        ),
        0
    );
    let certificate =
        q(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_REFUSES_CLIENT_CERTIFICATE);
    assert_eq!(answer(certificate, other, agents), 0);
    assert_eq!(
        answer(
            certificate,
            other,
            agents | bc::BC_AGENT_PERMISSION_FACT_ANY_TO_OFFER
        ),
        1
    );

    let takes = q(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_TAKES_REQUEST);
    let taken = |taken: u32| taken as i32;
    assert_eq!(
        answer(takes, other, 0),
        taken(bc::bc_agent_permission_taken_BC_AGENT_PERMISSION_TAKEN_NO)
    );
    assert_eq!(
        answer(takes, other, agents),
        taken(bc::bc_agent_permission_taken_BC_AGENT_PERMISSION_TAKEN_CANCELLED)
    );
    assert_eq!(
        answer(
            takes,
            other,
            agents | bc::BC_AGENT_PERMISSION_FACT_LINK_HANDLER_OFFER
        ),
        taken(bc::bc_agent_permission_taken_BC_AGENT_PERMISSION_TAKEN_DROPPED)
    );

    let popup = q(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_REFUSES_PAGE_POPUP);
    for menu in [0, bc::BC_AGENT_PERMISSION_FACT_SYSTEM_MENU] {
        assert_eq!(answer(popup, other, agents | menu), 1);
        assert_eq!(
            answer(
                popup,
                other,
                agents | menu | bc::BC_AGENT_PERMISSION_FACT_USERS_PRESS
            ),
            0
        );
    }

    let downloads = q(bc::bc_agent_permission_question_BC_AGENT_PERMISSION_DOWNLOAD_QUESTION);
    let d = |answer: u32| answer as i32;
    assert_eq!(
        answer(downloads, other, agents),
        d(bc::bc_agent_permission_download_BC_AGENT_PERMISSION_DOWNLOAD_CANCELLED)
    );
    assert_eq!(
        answer(
            downloads,
            other,
            agents | bc::BC_AGENT_PERMISSION_FACT_USERS_SETTING
        ),
        d(bc::bc_agent_permission_download_BC_AGENT_PERMISSION_DOWNLOAD_GOES_ON)
    );
    assert_eq!(
        answer(
            downloads,
            other,
            agents | bc::BC_AGENT_PERMISSION_FACT_USERS_SAVE_AS
        ),
        d(bc::bc_agent_permission_download_BC_AGENT_PERMISSION_DOWNLOAD_LEFT)
    );

    assert_eq!(answer(-1, other, agents), 1);
    assert_eq!(answer(1000, other, 0), 0);
}
