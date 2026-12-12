// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::cell::OnceCell;
use std::path::PathBuf;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSApplication, NSApplicationWillFinishLaunchingNotification};
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSLocale, NSNotification, NSNotificationCenter,
    NSObjectProtocol,
};

use crate::{QUEUE, Request, four_char_code};

const CORE_EVENT_CLASS: u32 = four_char_code(b"aevt");
const OPEN_DOCUMENTS: u32 = four_char_code(b"odoc");
const QUIT_APPLICATION: u32 = four_char_code(b"quit");
const DIRECT_OBJECT: u32 = four_char_code(b"----");

define_class!(
    // SAFETY: NSObject stellt an Unterklassen keine Anforderungen, und `Events`
    // implementiert kein `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ImposeMaticGNUtenbergEvents"]
    struct Events;

    // SAFETY: NSObjectProtocol verlangt nichts über NSObject hinaus.
    unsafe impl NSObjectProtocol for Events {}

    impl Events {
        // SAFETY: Signatur, wie sie NSAppleEventManager für Handler verlangt:
        // `- (void)handle:(NSAppleEventDescriptor *)event
        //    withReplyEvent:(NSAppleEventDescriptor *)reply`.
        #[unsafe(method(openDocuments:withReplyEvent:))]
        fn open_documents(
            &self,
            event: &NSAppleEventDescriptor,
            _reply: Option<&NSAppleEventDescriptor>,
        ) {
            QUEUE.push(Request::Open(file_paths(event)));
        }

        // SAFETY: wie `openDocuments:withReplyEvent:`.
        #[unsafe(method(quitApplication:withReplyEvent:))]
        fn quit_application(
            &self,
            _event: &NSAppleEventDescriptor,
            _reply: Option<&NSAppleEventDescriptor>,
        ) {
            QUEUE.push(Request::Quit);
        }

        // SAFETY: Aktion eines Menüpunkts: `- (void)action:(id)sender`.
        #[unsafe(method(requestQuit:))]
        fn request_quit(&self, _sender: Option<&AnyObject>) {
            QUEUE.push(Request::Quit);
        }
    }
);

impl Events {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: `init` von NSObject; `Events` hat keine eigenen Felder.
        unsafe { msg_send![super(this), init] }
    }
}

thread_local! {
    static EVENTS: OnceCell<Retained<Events>> = const { OnceCell::new() };
}

fn events(mtm: MainThreadMarker) -> Retained<Events> {
    EVENTS.with(|cell| cell.get_or_init(|| Events::new(mtm)).clone())
}

pub fn install() {
    if MainThreadMarker::new().is_none() {
        return;
    }
    let block = RcBlock::new(|_notification: NonNull<NSNotification>| {
        if let Some(mtm) = MainThreadMarker::new() {
            register_handlers(mtm);
        }
    });
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: Der Name ist eine Konstante von AppKit (lesen ist sicher, sie wird
    // nie geschrieben). Ohne Absender (`None`) zählt jeder; ohne Warteschlange
    // (`None`) läuft der Block synchron auf dem Thread, der die Mitteilung
    // schickt, hier dem Hauptthread von `-[NSApplication finishLaunching]`; der
    // Block prüft das trotzdem selbst. Er hält nichts fest.
    let observer = unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(NSApplicationWillFinishLaunchingNotification),
            None,
            None,
            &block,
        )
    };
    std::mem::forget(observer);
}

fn register_handlers(mtm: MainThreadMarker) {
    let events = events(mtm);
    let manager = NSAppleEventManager::sharedAppleEventManager();
    let handlers = [
        (OPEN_DOCUMENTS, sel!(openDocuments:withReplyEvent:)),
        (QUIT_APPLICATION, sel!(quitApplication:withReplyEvent:)),
    ];
    for (event_id, selector) in handlers {
        // SAFETY: `events` hat die Methode `selector` mit der Signatur eines
        // Handlers (siehe oben) und lebt bis zum Ende des Prozesses (EVENTS).
        // Klasse und Kennung sind FourCharCodes (`UInt32`).
        unsafe {
            let () = msg_send![
                &*manager,
                setEventHandler: &*events,
                andSelector: selector,
                forEventClass: CORE_EVENT_CLASS,
                andEventID: event_id
            ];
        }
    }
}

fn file_paths(event: &NSAppleEventDescriptor) -> Vec<PathBuf> {
    // SAFETY: `paramDescriptorForKeyword:` nimmt ein `AEKeyword` (`UInt32`) und
    // liefert nil oder einen Deskriptor.
    let direct: Option<Retained<NSAppleEventDescriptor>> =
        unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] };
    let Some(direct) = direct else {
        return Vec::new();
    };
    let count = direct.numberOfItems();
    let items: Vec<Retained<NSAppleEventDescriptor>> = if count > 0 {
        (1..=count)
            .filter_map(|index| direct.descriptorAtIndex(index))
            .collect()
    } else {
        vec![direct]
    };
    items
        .iter()
        .filter_map(|item| item.fileURLValue())
        .filter_map(|url| url.path())
        .map(|path| PathBuf::from(path.to_string()))
        .collect()
}

pub fn attach(wake: impl Fn() + Send + Sync + 'static) {
    QUEUE.set_wake(Box::new(wake));
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(menu) = NSApplication::sharedApplication(mtm).mainMenu() else {
        return;
    };
    let events = events(mtm);
    let target: &AnyObject = &events;
    for item in menu.itemArray().iter() {
        let Some(submenu) = item.submenu() else {
            continue;
        };
        for entry in submenu.itemArray().iter() {
            if entry.action() == Some(sel!(terminate:)) {
                // SAFETY: Ziel ist `events` (lebt bis zum Ende des Prozesses),
                // die Aktion `requestQuit:` ist dort mit der Signatur einer
                // Menüaktion definiert.
                unsafe {
                    entry.setTarget(Some(target));
                    entry.setAction(Some(sel!(requestQuit:)));
                }
            }
        }
    }
}

pub fn preferred_languages() -> Vec<String> {
    NSLocale::preferredLanguages()
        .iter()
        .map(|language| language.to_string())
        .collect()
}
