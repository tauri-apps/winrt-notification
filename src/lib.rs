// Copyright 2017-2022 allenbenz <allenbenz@users.noreply.github.com>
// Copyright 2022-2022 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

//! An incomplete wrapper over the WinRT toast api
//!
//! Tested in Windows 10 and 8.1. Untested in Windows 8, might work.
//!
//! Todo:
//!
//! * Add support for Adaptive Content
//!
//! Known Issues:
//!
//! * Will not work for Windows 7.
//!
//! Limitations:
//!
//! * Windows 8.1 only supports a single image, the last image (icon, hero, image) will be the one on the toast
//!
//! for xml schema details check out:
//!
//! * <https://docs.microsoft.com/en-us/uwp/schemas/tiles/toastschema/root-elements>
//! * <https://docs.microsoft.com/en-us/windows/uwp/controls-and-patterns/tiles-and-notifications-toast-xml-schema>
//! * <https://docs.microsoft.com/en-us/windows/uwp/controls-and-patterns/tiles-and-notifications-adaptive-interactive-toasts>
//! * <https://msdn.microsoft.com/library/14a07fce-d631-4bad-ab99-305b703713e6#Sending_toast_notifications_from_desktop_apps>
//!
//! For Windows 7 and older support look into Shell_NotifyIcon
//! * <https://msdn.microsoft.com/en-us/library/windows/desktop/ee330740(v=vs.85).aspx>
//! * <https://softwareengineering.stackexchange.com/questions/222339/using-the-system-tray-notification-area-app-in-windows-7>
//!
//! For actions look at <https://docs.microsoft.com/en-us/dotnet/api/microsoft.toolkit.uwp.notifications.toastactionscustom?view=win-comm-toolkit-dotnet-7.0>

use windows::{
    core::{h, IInspectable, Interface},
    Data::Xml::Dom::XmlDocument,
    Foundation::{Collections::StringMap, TypedEventHandler},
    UI::Notifications::{
        NotificationData, ToastActivatedEventArgs, ToastDismissedEventArgs, ToastFailedEventArgs,
        ToastNotificationManager,
    },
};

use std::fmt::Display;
use std::path::Path;
use std::str::FromStr;
use std::sync::{Arc, Mutex};

pub use windows::core::HSTRING;
pub use windows::UI::Notifications::NotificationUpdateResult;
pub use windows::UI::Notifications::ToastNotification;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Windows API error: {0}")]
    Os(#[from] windows::core::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// `ToastDismissalReason` is a struct representing the reason a toast notification was dismissed.
///
/// Variants:
/// - `UserCanceled`: The user explicitly dismissed the toast notification.
/// - `ApplicationHidden`: The application hid the toast notification programmatically.
/// - `TimedOut`: The toast notification was dismissed because it timed out.
pub use windows::UI::Notifications::ToastDismissalReason;

type ActivatedCallback = Arc<Mutex<dyn Fn(Option<String>) -> Result<()> + Send + 'static>>;
type DismissedCallback =
    Arc<Mutex<dyn Fn(Option<ToastDismissalReason>) -> Result<()> + Send + 'static>>;

pub struct Toast {
    duration: Option<Duration>,
    title: Option<String>,
    line1: Option<String>,
    line2: Option<String>,
    images: Vec<Image>,
    audio: Option<Sound>,
    app_id: String,
    progress: Option<Progress>,
    scenario: Option<Scenario>,
    launch: Option<String>,
    on_activated: Option<ActivatedCallback>,
    on_dismissed: Option<DismissedCallback>,
    buttons: Vec<Button>,
}

#[derive(Clone, Copy)]
pub enum Duration {
    /// 7 seconds
    Short,

    /// 25 seconds
    Long,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sound {
    Default,
    IM,
    Mail,
    Reminder,
    SMS,
    /// Play the loopable sound only once
    Single(LoopableSound),
    /// Loop the loopable sound for the entire duration of the toast
    Loop(LoopableSound),
}

impl TryFrom<&str> for Sound {
    type Error = SoundParsingError;

    fn try_from(value: &str) -> std::result::Result<Self, Self::Error> {
        Self::from_str(value)
    }
}

impl FromStr for Sound {
    type Err = SoundParsingError;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        Ok(match s {
            "Default" => Sound::Default,
            "IM" => Sound::IM,
            "Mail" => Sound::Mail,
            "Reminder" => Sound::Reminder,
            "SMS" => Sound::SMS,
            _ => Sound::Single(LoopableSound::from_str(s)?),
        })
    }
}

impl Display for Sound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match &self {
                Sound::Default => "Default",
                Sound::IM => "IM",
                Sound::Mail => "Mail",
                Sound::Reminder => "Reminder",
                Sound::SMS => "SMS",
                Sound::Single(s) | Sound::Loop(s) => return write!(f, "{s}"),
            }
        )
    }
}

struct Button {
    content: String,
    action: String,
}

/// Sounds suitable for Looping
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoopableSound {
    Alarm,
    Alarm2,
    Alarm3,
    Alarm4,
    Alarm5,
    Alarm6,
    Alarm7,
    Alarm8,
    Alarm9,
    Alarm10,
    Call,
    Call2,
    Call3,
    Call4,
    Call5,
    Call6,
    Call7,
    Call8,
    Call9,
    Call10,
}

#[derive(Debug)]
pub struct SoundParsingError;
impl Display for SoundParsingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "couldn't parse string as a valid sound")
    }
}
impl std::error::Error for SoundParsingError {}

impl TryFrom<&str> for LoopableSound {
    type Error = SoundParsingError;

    fn try_from(value: &str) -> std::result::Result<Self, Self::Error> {
        Self::from_str(value)
    }
}

impl FromStr for LoopableSound {
    type Err = SoundParsingError;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        Ok(match s {
            "Alarm" => LoopableSound::Alarm,
            "Alarm2" => LoopableSound::Alarm2,
            "Alarm3" => LoopableSound::Alarm3,
            "Alarm4" => LoopableSound::Alarm4,
            "Alarm5" => LoopableSound::Alarm5,
            "Alarm6" => LoopableSound::Alarm6,
            "Alarm7" => LoopableSound::Alarm7,
            "Alarm8" => LoopableSound::Alarm8,
            "Alarm9" => LoopableSound::Alarm9,
            "Alarm10" => LoopableSound::Alarm10,
            "Call" => LoopableSound::Call,
            "Call2" => LoopableSound::Call2,
            "Call3" => LoopableSound::Call3,
            "Call4" => LoopableSound::Call4,
            "Call5" => LoopableSound::Call5,
            "Call6" => LoopableSound::Call6,
            "Call7" => LoopableSound::Call7,
            "Call8" => LoopableSound::Call8,
            "Call9" => LoopableSound::Call9,
            "Call10" => LoopableSound::Call10,
            _ => return Err(SoundParsingError),
        })
    }
}

impl Display for LoopableSound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                LoopableSound::Alarm => "Alarm",
                LoopableSound::Alarm2 => "Alarm2",
                LoopableSound::Alarm3 => "Alarm3",
                LoopableSound::Alarm4 => "Alarm4",
                LoopableSound::Alarm5 => "Alarm5",
                LoopableSound::Alarm6 => "Alarm6",
                LoopableSound::Alarm7 => "Alarm7",
                LoopableSound::Alarm8 => "Alarm8",
                LoopableSound::Alarm9 => "Alarm9",
                LoopableSound::Alarm10 => "Alarm10",
                LoopableSound::Call => "Call",
                LoopableSound::Call2 => "Call2",
                LoopableSound::Call3 => "Call3",
                LoopableSound::Call4 => "Call4",
                LoopableSound::Call5 => "Call5",
                LoopableSound::Call6 => "Call6",
                LoopableSound::Call7 => "Call7",
                LoopableSound::Call8 => "Call8",
                LoopableSound::Call9 => "Call9",
                LoopableSound::Call10 => "Call10",
            }
        )
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq)]
pub enum IconCrop {
    Square,
    Circular,
}

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum Scenario {
    /// The normal toast behavior.
    Default,
    /// This will be displayed pre-expanded and stay on the user's screen till dismissed. Audio will loop by default and will use alarm audio.
    Alarm,
    /// This will be displayed pre-expanded and stay on the user's screen till dismissed.
    Reminder,
    /// This will be displayed pre-expanded in a special call format and stay on the user's screen till dismissed. Audio will loop by default and will use ringtone audio.
    IncomingCall,
}

#[derive(Clone)]
pub struct Progress {
    /// Define a tag to uniquely identify the notification, in order update the notification data later.
    pub tag: String,
    /// Gets or sets an optional title string. Supports data binding.
    pub title: String,
    /// Gets or sets a status string (required), which is displayed underneath the progress bar on the left. This string should reflect the status of the operation, like "Downloading..." or "Installing..."
    pub status: String,
    /// Gets or sets the value of the progress bar. Supports data binding. Defaults to 0. Can either be a double between 0.0 and 1.0,
    pub value: f32,
    /// Gets or sets an optional string to be displayed instead of the default percentage string.
    pub value_string: String,
}

impl Progress {
    fn tag(&self) -> HSTRING {
        HSTRING::from(&self.tag)
    }

    fn title(&self) -> HSTRING {
        HSTRING::from(&self.title)
    }

    fn status(&self) -> HSTRING {
        HSTRING::from(&self.status)
    }

    fn value(&self) -> HSTRING {
        HSTRING::from(&self.value.to_string())
    }

    fn value_string(&self) -> HSTRING {
        HSTRING::from(&self.value_string)
    }
}

struct Image {
    source: String,
    alt_text: String,
    // Win 10+
    placement: Option<String>,
    // Win 10+
    crop_type: Option<IconCrop>,
}

impl Toast {
    /// This can be used if you do not have a AppUserModelID.
    ///
    /// However, the toast will erroneously report its origin as powershell.
    pub const POWERSHELL_APP_ID: &'static str = "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\
                                                 \\WindowsPowerShell\\v1.0\\powershell.exe";
    /// Constructor for the toast builder.
    ///
    /// app_id is the running application's [AppUserModelID][1].
    ///
    /// [1]: https://msdn.microsoft.com/en-us/library/windows/desktop/dd378459(v=vs.85).aspx
    ///
    /// If the program you are using this in was not installed, use Toast::POWERSHELL_APP_ID for now
    #[allow(dead_code)]
    pub fn new(app_id: &str) -> Toast {
        Toast {
            duration: None,
            title: None,
            line1: None,
            line2: None,
            images: Vec::new(),
            audio: Some(Sound::Default),
            app_id: app_id.to_string(),
            progress: None,
            scenario: None,
            launch: None,
            on_activated: None,
            on_dismissed: None,
            buttons: Vec::new(),
        }
    }

    /// Sets the title of the toast.
    ///
    /// Will be white.
    /// Supports Unicode ✓
    pub fn title(mut self, content: &str) -> Toast {
        self.title = Some(content.to_string());
        self
    }

    /// Add/Sets the first line of text below title.
    ///
    /// Will be grey.
    /// Supports Unicode ✓
    pub fn text1(mut self, content: &str) -> Toast {
        self.line1 = Some(content.to_string());
        self
    }

    /// Add/Sets the second line of text below title.
    ///
    /// Will be grey.
    /// Supports Unicode ✓
    pub fn text2(mut self, content: &str) -> Toast {
        self.line2 = Some(content.to_string());
        self
    }

    /// Set the length of time to show the toast
    pub fn duration(mut self, duration: Duration) -> Toast {
        self.duration = Some(duration);
        self
    }

    /// Set the scenario of the toast
    ///
    /// The system keeps the notification on screen until the user acts upon/dismisses it.
    /// The system also plays the suitable notification sound as well.
    pub fn scenario(mut self, scenario: Scenario) -> Toast {
        self.scenario = Some(scenario);
        self
    }

    /// Set the launch arguments for the toast.
    ///
    /// This string is passed to [`on_activated`](Self::on_activated) when the user clicks the toast body.
    /// If not set or empty, [`on_activated`](Self::on_activated) receives `None`.
    pub fn launch(mut self, arguments: &str) -> Toast {
        self.launch = Some(arguments.to_string());
        self
    }

    /// Set the icon shown in the upper left of the toast
    ///
    /// Source paths must be absolute and not contain a UNC prefix.
    ///
    /// The default is determined by your app id.
    /// If you are using the powershell workaround, it will be the powershell icon
    pub fn icon(mut self, source: &Path, crop: IconCrop, alt_text: &str) -> Toast {
        if is_newer_than_windows81() {
            self.images.push(Image {
                source: source.display().to_string(),
                alt_text: alt_text.to_string(),
                placement: Some("appLogoOverride".to_string()),
                crop_type: Some(crop),
            });
            self
        } else {
            // Win81 rejects the above xml, so we fall back to a simpler call
            self.image(source, alt_text)
        }
    }

    /// Add/Set a Hero image for the toast.
    ///
    /// Source paths must be absolute and not contain a UNC prefix.
    ///
    /// This will be above the toast text and the icon.
    pub fn hero(mut self, source: &Path, alt_text: &str) -> Toast {
        if is_newer_than_windows81() {
            self.images.push(Image {
                source: source.display().to_string(),
                alt_text: alt_text.to_string(),
                placement: Some("Hero".to_string()),
                crop_type: None,
            });
            self
        } else {
            // win81 rejects the above xml, so we fall back to a simpler call
            self.image(source, alt_text)
        }
    }

    /// Add an image to the toast.
    ///
    /// Source paths must be absolute and not contain a UNC prefix.
    ///
    /// May be done many times.
    /// Will appear below text.
    pub fn image(mut self, source: &Path, alt_text: &str) -> Toast {
        if !is_newer_than_windows81() {
            // win81 cannot have more than 1 image and shows nothing if there is more than that
            self.images.clear();
        }
        self.images.push(Image {
            source: source.display().to_string(),
            alt_text: alt_text.to_string(),
            placement: None,
            crop_type: None,
        });
        self
    }

    /// Set the sound for the toast or `None` to silence it.
    ///
    /// Default is [Some(Sound::Default)](enum.Sound.html).
    pub fn sound(mut self, src: Option<Sound>) -> Toast {
        self.audio = src;
        self
    }

    /// Adds a button to the notification
    /// `content` is the text of the button.
    /// `action` will be sent as an argument [on_activated](Self::on_activated) when the button is clicked.
    pub fn add_button(mut self, content: &str, action: &str) -> Toast {
        self.buttons.push(Button {
            content: content.to_owned(),
            action: action.to_owned(),
        });
        self
    }

    /// Set the progress for the toast
    pub fn progress(mut self, progress: &Progress) -> Toast {
        self.progress = Some(progress.clone());
        self
    }

    /// Set the function to be called when the toast is activated.
    ///
    /// When a button added via [`add_button`](Self::add_button) is clicked, `f` receives its `action`.
    /// When the toast body is clicked, `f` receives the value set via [`launch`](Self::launch),
    /// or `None` if no launch arguments were set (or if empty).
    // HACK: f is static so that we know the function is valid to call.
    //       this would be nice to remove at some point
    pub fn on_activated<F>(mut self, f: F) -> Self
    where
        F: Fn(Option<String>) -> Result<()> + Send + 'static,
    {
        self.on_activated = Some(Arc::new(Mutex::new(f)));
        self
    }

    fn get_activated_action(insp: &Option<IInspectable>) -> Option<String> {
        if let Some(insp) = insp {
            if let Ok(args) = insp.cast::<ToastActivatedEventArgs>() {
                if let Ok(arguments) = args.Arguments() {
                    if !arguments.is_empty() {
                        return Some(arguments.to_string());
                    }
                }
            }
        }
        None
    }

    /// Set the function to be called when the toast is dismissed
    /// `f` will be called with the reason the toast was dismissed.
    /// If the toast was dismissed by the user, the reason will be `ToastDismissalReason::UserCanceled`.
    /// If the toast was dismissed by the application, the reason will be `ToastDismissalReason::ApplicationHidden`.
    /// If the toast was dismissed because it timed out, the reason will be `ToastDismissalReason::TimedOut`.
    /// If the reason is unknown, the reason will be `None`.
    ///
    /// # Example
    /// ```rust
    /// use tauri_winrt_notification::{Toast, ToastDismissalReason};
    ///
    /// let toast = Toast::new(Toast::POWERSHELL_APP_ID);
    /// toast.on_dismissed(|reason| {
    ///     match reason {
    ///         Some(ToastDismissalReason::UserCanceled) => println!("UserCanceled"),
    ///         Some(ToastDismissalReason::ApplicationHidden) => println!("ApplicationHidden"),
    ///         Some(ToastDismissalReason::TimedOut) => println!("TimedOut"),
    ///         _ => println!("Unknown"),
    ///     }
    ///     Ok(())
    /// }).show().expect("notification failed");
    /// ```
    pub fn on_dismissed<F>(mut self, f: F) -> Self
    where
        F: Fn(Option<ToastDismissalReason>) -> Result<()> + Send + 'static,
    {
        self.on_dismissed = Some(Arc::new(Mutex::new(f)));
        self
    }

    fn get_dismissed_reason(
        args: &Option<ToastDismissedEventArgs>,
    ) -> Option<ToastDismissalReason> {
        if let Some(args) = args {
            if let Ok(reason) = args.Reason() {
                return Some(reason);
            }
        }
        None
    }

    fn create_template(&self) -> Result<ToastNotification> {
        let xml_doc = XmlDocument::new()?;

        let template_binding = if is_newer_than_windows81() {
            h!("ToastGeneric")
        } else {
            // Need to do this or an empty placeholder will be shown if no image is set
            if self.images.is_empty() {
                h!("ToastText04")
            } else {
                h!("ToastImageAndText04")
            }
        };

        let xml_el_toast = xml_doc.CreateElement(h!("toast"))?;
        let xml_el_visual = xml_doc.CreateElement(h!("visual"))?;
        let xml_el_binding = xml_doc.CreateElement(h!("binding"))?;

        if let Some(duration) = self.duration {
            let duration = match duration {
                Duration::Long => h!("long"),
                Duration::Short => h!("short"),
            };
            xml_el_toast.SetAttribute(h!("duration"), duration)?;
        }

        if let Some(scenario) = self.scenario {
            let scenario = match scenario {
                Scenario::Default => h!(""),
                Scenario::Alarm => h!("alarm"),
                Scenario::Reminder => h!("reminder"),
                Scenario::IncomingCall => h!("incomingCall"),
            };
            xml_el_toast.SetAttribute(h!("scenario"), scenario)?;
        }

        if let Some(launch) = &self.launch {
            xml_el_toast.SetAttribute(h!("launch"), &HSTRING::from(launch))?;
        }

        xml_el_binding.SetAttribute(h!("template"), template_binding)?;

        for image in &self.images {
            let xml_el = xml_doc.CreateElement(h!("image"))?;
            // This doesn't seem to be required. Also setting the same ID for all images sounds wrong but is kept to keep behavior unchanged.
            // It may be required in Windows 8.
            xml_el.SetAttribute(h!("id"), h!("1"))?;
            xml_el.SetAttribute(
                h!("src"),
                &format!("file:///{}", image.source.clone()).into(),
            )?;
            xml_el.SetAttribute(h!("alt"), &HSTRING::from(&image.alt_text))?;
            if let Some(placement) = &image.placement {
                xml_el.SetAttribute(h!("placement"), &placement.into())?;
            }
            if let Some(crop_type) = image.crop_type {
                if crop_type == IconCrop::Circular {
                    xml_el.SetAttribute(h!("hint-crop"), h!("circle"))?;
                }
            };

            xml_el_binding.AppendChild(&xml_el)?;
        }

        if let Some(title) = &self.title {
            let xml_el = xml_doc.CreateElement(h!("text"))?;
            xml_el.SetAttribute(h!("id"), h!("1"))?;
            xml_el.SetInnerText(&title.into())?;
            xml_el_binding.AppendChild(&xml_el)?;
        }

        if let Some(line1) = &self.line1 {
            let xml_el = xml_doc.CreateElement(h!("text"))?;
            xml_el.SetAttribute(h!("id"), h!("2"))?;
            xml_el.SetInnerText(&line1.into())?;
            xml_el_binding.AppendChild(&xml_el)?;
        }

        if let Some(line2) = &self.line2 {
            let xml_el = xml_doc.CreateElement(h!("text"))?;
            xml_el.SetAttribute(h!("id"), h!("3"))?;
            xml_el.SetInnerText(&line2.into())?;
            xml_el_binding.AppendChild(&xml_el)?;
        }

        if let Some(progress) = &self.progress {
            let xml_el = xml_doc.CreateElement(h!("progress"))?;
            xml_el.SetAttribute(h!("title"), &progress.title())?;
            xml_el.SetAttribute(h!("value"), &progress.value())?;
            xml_el.SetAttribute(h!("valueStringOverride"), &progress.value_string())?;
            xml_el.SetAttribute(h!("status"), &progress.status())?;
            xml_el_binding.AppendChild(&xml_el)?;
        }

        xml_el_visual.AppendChild(&xml_el_binding)?;
        xml_el_toast.AppendChild(&xml_el_visual)?;

        // audio
        if let Some(sound) = self.audio {
            if sound != Sound::Default {
                let xml_el = xml_doc.CreateElement(h!("audio"))?;
                match sound {
                    Sound::Default => unreachable!(),
                    Sound::Single(loopable_sound) => {
                        xml_el.SetAttribute(
                            h!("src"),
                            &format!("ms-winsoundevent:Notification.Looping.{loopable_sound}")
                                .into(),
                        )?;
                    }
                    Sound::Loop(loopable_sound) => {
                        xml_el.SetAttribute(
                            h!("src"),
                            &format!("ms-winsoundevent:Notification.Looping.{loopable_sound}")
                                .into(),
                        )?;
                        xml_el.SetAttribute(h!("loop"), h!("true"))?;
                    }
                    _ => {
                        xml_el.SetAttribute(
                            h!("src"),
                            &format!("ms-winsoundevent:Notification.{sound}").into(),
                        )?;
                    }
                }
                xml_el_toast.AppendChild(&xml_el)?;
            }
        } else {
            let xml_el = xml_doc.CreateElement(h!("audio"))?;
            xml_el.SetAttribute(h!("silent"), h!("true"))?;
            xml_el_toast.AppendChild(&xml_el)?;
        }

        if !self.buttons.is_empty() {
            let xml_el_actions = xml_doc.CreateElement(h!("actions"))?;
            for button in &self.buttons {
                let xml_el = xml_doc.CreateElement(h!("action"))?;
                xml_el.SetAttribute(h!("content"), &HSTRING::from(&button.content))?;
                xml_el.SetAttribute(h!("arguments"), &HSTRING::from(&button.action))?;
                xml_el_actions.AppendChild(&xml_el)?;
            }
            xml_el_toast.AppendChild(&xml_el_actions)?;
        }

        xml_doc.AppendChild(&xml_el_toast)?;

        // Create the toast
        ToastNotification::CreateToastNotification(&xml_doc).map_err(Into::into)
    }

    /// Update progress bar title, status, progress value, progress value string
    /// If the notification update is successful, the reason will be `NotificationUpdateResult::Succeeded`.
    /// If the update notification fails, the reason will be `NotificationUpdateResult::Failed`.
    /// If no notification is found, the reason will be `NotificationUpdateResult::NotificationNotFound`.
    ///
    /// # Example
    /// ```rust
    /// use std::{thread::sleep, time::Duration as StdDuration};
    /// use tauri_winrt_notification::{Toast, Progress};
    ///
    /// let mut progress = Progress {
    ///     tag: "my_tag".to_string(),
    ///     title: "video.mp4".to_string(),
    ///     status: "Transferring files...".to_string(),
    ///     value: 0.0,
    ///     value_string: "0/1000 MB".to_string(),
    /// };
    ///
    /// let toast = Toast::new(Toast::POWERSHELL_APP_ID).progress(&progress);
    /// toast.show().expect("notification failed");
    ///
    /// for i in 1..=10 {
    ///     sleep(StdDuration::from_secs(1));
    ///
    ///     progress.value = i as f32 / 10.0;
    ///     progress.value_string = format!("{}/1000 MB", i * 100);
    ///
    ///     if i == 10 {
    ///         progress.status = String::from("Completed!");
    ///     };
    ///
    ///     toast.set_progress(&progress).expect("failed to set notification progress");
    /// }
    /// ```
    pub fn set_progress(&self, progress: &Progress) -> Result<NotificationUpdateResult> {
        let map = StringMap::new()?;
        map.Insert(h!("progressTitle"), &progress.title())?;
        map.Insert(h!("progressStatus"), &progress.status())?;
        map.Insert(h!("progressValue"), &progress.value())?;
        map.Insert(h!("progressValueString"), &progress.value_string())?;

        let data = NotificationData::CreateNotificationDataWithValuesAndSequenceNumber(&map, 2)?;

        let toast_notifier =
            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(&self.app_id))?;

        toast_notifier
            .UpdateWithTag(&data, &progress.tag())
            .map_err(Into::into)
    }

    /// Display the toast on the screen
    pub fn show(&self) -> Result<()> {
        let toast_template = self.create_template()?;
        let registered = if self.on_activated.is_some() || self.on_dismissed.is_some() {
            Some(attach_event_handlers(
                &toast_template,
                self.on_activated.as_ref(),
                self.on_dismissed.as_ref(),
            )?)
        } else {
            None
        };

        let toast_notifier =
            match ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(&self.app_id))
            {
                Ok(notifier) => notifier,
                Err(err) => {
                    if let Some(handlers) = &registered {
                        EventTokens::cleanup(&handlers.tokens, &toast_template);
                    }
                    return Err(err.into());
                }
            };

        if let Some(progress) = &self.progress {
            let setup_res: Result<()> = (|| {
                toast_template.SetTag(&progress.tag())?;

                let map = StringMap::new()?;
                map.Insert(h!("progressTitle"), &progress.title())?;
                map.Insert(h!("progressStatus"), &progress.status())?;
                map.Insert(h!("progressValue"), &progress.value())?;
                map.Insert(h!("progressValueString"), &progress.value_string())?;

                let data =
                    NotificationData::CreateNotificationDataWithValuesAndSequenceNumber(&map, 1)?;
                toast_template.SetData(&data)?;
                Ok(())
            })();
            if let Err(err) = setup_res {
                if let Some(handlers) = &registered {
                    EventTokens::cleanup(&handlers.tokens, &toast_template);
                }
                return Err(err);
            }
        }

        // Show the toast.
        let result = toast_notifier.Show(&toast_template).map_err(Into::into);
        if result.is_err() {
            if let Some(handlers) = &registered {
                EventTokens::cleanup(&handlers.tokens, &toast_template);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        result
    }
}

#[derive(Default)]
struct EventTokens {
    activated: Option<i64>,
    dismissed: Option<i64>,
    failed: Option<i64>,
}

impl EventTokens {
    fn cleanup(shared: &Mutex<Self>, toast: &ToastNotification) {
        let tokens = {
            let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *guard)
        };
        if let Some(token) = tokens.activated {
            let _ = toast.RemoveActivated(token);
        }
        if let Some(token) = tokens.dismissed {
            let _ = toast.RemoveDismissed(token);
        }
        if let Some(token) = tokens.failed {
            let _ = toast.RemoveFailed(token);
        }
    }
}

struct CleanupGuard<'a> {
    tokens: &'a Mutex<EventTokens>,
    toast: Option<&'a ToastNotification>,
}

impl Drop for CleanupGuard<'_> {
    fn drop(&mut self) {
        if let Some(toast) = self.toast {
            EventTokens::cleanup(self.tokens, toast);
        }
    }
}

struct RegisteredHandlers {
    tokens: Arc<Mutex<EventTokens>>,
    #[cfg(test)]
    activated: Option<TypedEventHandler<ToastNotification, IInspectable>>,
    #[cfg(test)]
    dismissed: TypedEventHandler<ToastNotification, ToastDismissedEventArgs>,
    #[cfg(test)]
    failed: TypedEventHandler<ToastNotification, ToastFailedEventArgs>,
}

fn attach_event_handlers(
    toast: &ToastNotification,
    on_activated: Option<&ActivatedCallback>,
    on_dismissed: Option<&DismissedCallback>,
) -> Result<RegisteredHandlers> {
    let tokens = Arc::new(Mutex::new(EventTokens::default()));

    let activated = on_activated.map(|user_handler| {
        let user_handler = Arc::clone(user_handler);
        let tokens_ref = Arc::clone(&tokens);
        TypedEventHandler::<ToastNotification, IInspectable>::new(move |sender, insp| {
            let _guard = CleanupGuard {
                tokens: &tokens_ref,
                toast: sender.as_ref(),
            };
            let action = Toast::get_activated_action(&insp.as_ref().cloned());
            let _ = user_handler.lock().unwrap_or_else(|e| e.into_inner())(action);
            Ok(())
        })
    });

    let dismissed = {
        let user_handler = on_dismissed.cloned();
        let tokens_ref = Arc::clone(&tokens);
        TypedEventHandler::<ToastNotification, ToastDismissedEventArgs>::new(move |sender, args| {
            let _guard = CleanupGuard {
                tokens: &tokens_ref,
                toast: sender.as_ref(),
            };
            if let Some(handler) = &user_handler {
                let reason = Toast::get_dismissed_reason(&args.as_ref().cloned());
                let _ = handler.lock().unwrap_or_else(|e| e.into_inner())(reason);
            }
            Ok(())
        })
    };

    let failed = {
        let tokens_ref = Arc::clone(&tokens);
        TypedEventHandler::<ToastNotification, ToastFailedEventArgs>::new(move |sender, _| {
            if let Some(toast) = sender.as_ref() {
                EventTokens::cleanup(&tokens_ref, toast);
            }
            Ok(())
        })
    };

    if let Some(handler) = &activated {
        let token = toast.Activated(handler)?;
        tokens.lock().unwrap_or_else(|e| e.into_inner()).activated = Some(token);
    }

    match toast.Dismissed(&dismissed) {
        Ok(token) => tokens.lock().unwrap_or_else(|e| e.into_inner()).dismissed = Some(token),
        Err(err) => {
            EventTokens::cleanup(&tokens, toast);
            return Err(err.into());
        }
    }

    match toast.Failed(&failed) {
        Ok(token) => tokens.lock().unwrap_or_else(|e| e.into_inner()).failed = Some(token),
        Err(err) => {
            EventTokens::cleanup(&tokens, toast);
            return Err(err.into());
        }
    }

    Ok(RegisteredHandlers {
        tokens,
        #[cfg(test)]
        activated,
        #[cfg(test)]
        dismissed,
        #[cfg(test)]
        failed,
    })
}

fn is_newer_than_windows81() -> bool {
    let os = windows_version::OsVersion::current();
    os.major > 6
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_toast() {
        let toast = Toast::new(Toast::POWERSHELL_APP_ID);
        toast
            .hero(
                &Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/test/flower.jpeg"),
                "flower",
            )
            .icon(
                &Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/test/chick.jpeg"),
                IconCrop::Circular,
                "chicken",
            )
            .title("title")
            .text1("line1")
            .text2("line2")
            .duration(Duration::Short)
            //.sound(Some(Sound::Loop(LoopableSound::Call)))
            //.sound(Some(Sound::SMS))
            .sound(None)
            .show()
            // silently consume errors
            .expect("notification failed");
    }

    #[test]
    fn create_template_xml_simple() {
        let expected = r#"<toast><visual><binding template="ToastGeneric"/></visual><audio silent="true"/></toast>"#;
        let toast = Toast::new(Toast::POWERSHELL_APP_ID);
        let template = toast.create_template().unwrap();
        assert_eq!(
            template
                .Content()
                .unwrap()
                .GetXml()
                .unwrap()
                .to_string_lossy(),
            expected
        );
    }

    #[test]
    fn create_template_xml_audio_loop() {
        let expected = r#"<toast><visual><binding template="ToastGeneric"/></visual><progress src="ms-winsoundevent:Notification.Looping.Call" loop="true"/></toast>"#;
        let toast =
            Toast::new(Toast::POWERSHELL_APP_ID).sound(Some(Sound::Loop(LoopableSound::Call)));

        let template = toast.create_template().unwrap();
        assert_eq!(
            template
                .Content()
                .unwrap()
                .GetXml()
                .unwrap()
                .to_string_lossy(),
            expected
        );
    }

    #[test]
    fn create_template_xml_full() {
        let img1 = &Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/test/flower.jpeg");
        let img2 = &Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/test/chick.jpeg");
        let expected = format!(
            r#"<toast duration="short"><visual><binding template="ToastGeneric"><image id="1" src="file:///{}" alt="flower" placement="Hero"/><image id="1" src="file:///{}" alt="chicken" placement="appLogoOverride" hint-crop="circle"/><text id="1">title</text><text id="2">line1</text><text id="3">line2</text></binding></visual><audio silent="true"/></toast>"#,
            img1.display(),
            img2.display()
        );
        let toast = Toast::new(Toast::POWERSHELL_APP_ID)
            .hero(img1, "flower")
            .icon(img2, IconCrop::Circular, "chicken")
            .title("title")
            .text1("line1")
            .text2("line2")
            .duration(Duration::Short)
            .sound(None);

        let template = toast.create_template().unwrap();
        assert_eq!(
            template
                .Content()
                .unwrap()
                .GetXml()
                .unwrap()
                .to_string_lossy(),
            expected
        );
    }

    #[test]
    fn create_template_xml_launch() {
        let expected = r#"<toast launch="action=open&amp;id=&quot;42&quot;"><visual><binding template="ToastGeneric"/></visual><actions><action content="Open" arguments="open:42"/></actions></toast>"#;
        let toast = Toast::new(Toast::POWERSHELL_APP_ID)
            .launch(r#"action=open&id="42""#)
            .add_button("Open", "open:42");

        let template = toast.create_template().unwrap();
        assert_eq!(
            template
                .Content()
                .unwrap()
                .GetXml()
                .unwrap()
                .to_string_lossy(),
            expected
        );
    }

    #[test]
    fn create_template_xml_launch_with_toast_attributes() {
        let expected = r#"<toast duration="short" scenario="reminder" launch="open:123"><visual><binding template="ToastGeneric"/></visual></toast>"#;
        let toast = Toast::new(Toast::POWERSHELL_APP_ID)
            .duration(Duration::Short)
            .scenario(Scenario::Reminder)
            .launch("open:123");

        let template = toast.create_template().unwrap();
        assert_eq!(
            template
                .Content()
                .unwrap()
                .GetXml()
                .unwrap()
                .to_string_lossy(),
            expected
        );
    }

    #[cfg(windows)]
    fn process_handle_count() -> u32 {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentProcess() -> *mut std::ffi::c_void;
            fn GetProcessHandleCount(
                h_process: *mut std::ffi::c_void,
                pdw_handle_count: *mut u32,
            ) -> i32;
        }
        let mut count = 0u32;
        let ok = unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) };
        assert_ne!(ok, 0, "GetProcessHandleCount failed");
        count
    }

    #[cfg(windows)]
    #[test]
    fn event_handlers_remove_tokens_and_release_handles_on_terminal_events() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        // Warm up WinRT once so one-time runtime handles are excluded from the delta.
        {
            let toast = Toast::new(Toast::POWERSHELL_APP_ID)
                .on_activated(|_| Ok(()))
                .on_dismissed(|_| Ok(()));
            let template = toast.create_template().unwrap();
            let handlers = attach_event_handlers(
                &template,
                toast.on_activated.as_ref(),
                toast.on_dismissed.as_ref(),
            )
            .unwrap();
            handlers.dismissed.Invoke(&template, None).unwrap();
        }

        let activated_calls = Arc::new(AtomicUsize::new(0));
        let dismissed_calls = Arc::new(AtomicUsize::new(0));
        let before = process_handle_count();

        for i in 0..40 {
            let act_counter = Arc::clone(&activated_calls);
            let dis_counter = Arc::clone(&dismissed_calls);
            let toast = Toast::new(Toast::POWERSHELL_APP_ID)
                .title("test")
                .on_activated(move |_| {
                    act_counter.fetch_add(1, Ordering::Relaxed);
                    Ok(())
                })
                .on_dismissed(move |_| {
                    dis_counter.fetch_add(1, Ordering::Relaxed);
                    Ok(())
                });
            let template = toast.create_template().unwrap();
            let handlers = attach_event_handlers(
                &template,
                toast.on_activated.as_ref(),
                toast.on_dismissed.as_ref(),
            )
            .unwrap();
            match i % 3 {
                0 => handlers
                    .activated
                    .as_ref()
                    .unwrap()
                    .Invoke(&template, None)
                    .unwrap(),
                1 => handlers.dismissed.Invoke(&template, None).unwrap(),
                _ => handlers.failed.Invoke(&template, None).unwrap(),
            }
            let guard = handlers.tokens.lock().unwrap();
            assert_eq!(guard.activated, None);
            assert_eq!(guard.dismissed, None);
            assert_eq!(guard.failed, None);
        }

        let after = process_handle_count();
        assert_eq!(
            after,
            before,
            "expected no leaked handles after terminal events, delta={}",
            after as i64 - before as i64
        );
        assert_eq!(activated_calls.load(Ordering::Relaxed), 14);
        assert_eq!(dismissed_calls.load(Ordering::Relaxed), 13);
    }
}
