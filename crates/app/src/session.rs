use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use stardisplay_core::edit::{EditError, SaveEdit, Warp};
use stardisplay_core::icon::Icon;
use stardisplay_core::layout::{Arrangement, Icons, Layout};
use stardisplay_core::locate::SaveLocation;
use stardisplay_core::memory::N64Memory;
use stardisplay_core::rom::{Rom, Totals};
use stardisplay_core::save::SaveFile;
use stardisplay_core::scene::{Intro, LastStar, Options, Window};
use stardisplay_core::snapshot::{self, Collectables, Play, Snapshot, SnapshotError};
use stardisplay_emulator::Project64;
use tokio::sync::{mpsc, watch};
use tokio::time::{MissedTickBehavior, interval, sleep};

use crate::layouts::{self, Layouts};
use crate::sync::{Room, RoomEvent};

const TICK: Duration = Duration::from_millis(30);
const SEARCH_PAUSE: Duration = Duration::from_secs(1);
const RESET_TIMER: std::ops::RangeInclusive<i32> = 60..=200;

const GAME_CLOSED: &str = "The game was closed in the meantime. Nothing was changed.";

pub type Notices = watch::Sender<String>;
pub type Edit = Box<dyn FnOnce(&mut Layout) -> Result<(), String> + Send>;

pub enum Command {
    PickFile(u8),
    Scroll(i32),
    ResetHighlight,
    SetMaxRows(usize),
    SetEditing(bool),
    SetFitting(bool),
    Edit(Edit),
    IconsFromGame,
    LoadLayout,
    LoadDefaultLayout,
    OpenLayout(PathBuf),
    SaveLayout,
    SaveLayoutAs(PathBuf),
    LeaveLayout { save: bool },
    EditSave { target: Target, edit: SaveEdit },
    Warp { target: Target, warp: Warp },
    SetDeleteOnReset(bool),
    Join(Room),
    LeaveRoom,
    ForgetOthers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub session: u64,
    pub slot: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Intro { intro: Intro, denied: bool },
    Display(Box<Display>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    pub layout: Arc<Layout>,
    pub from_parallel_launcher: bool,
    pub layout_of: String,
    pub rom_name: String,
    pub other_hack_waits: bool,
    pub save: SaveFile,
    pub others: Vec<u8>,
    pub sharing_paused: Option<String>,
    pub target: Target,
    pub collectables: Collectables,
    pub level: Option<u8>,
    pub last_star: LastStar,
    pub first_row: usize,
    pub decomp: bool,
    pub project64: Option<Project64>,
    pub can_write: bool,
    pub delete_on_reset: bool,
}

impl From<Intro> for State {
    fn from(intro: Intro) -> Self {
        Self::Intro { intro, denied: false }
    }
}

pub fn publish(states: &watch::Sender<State>, state: State) {
    states.send_if_modified(|shown| {
        let changed = *shown != state;
        *shown = state;
        changed
    });
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    None,
    Chosen,
    Edited,
}

struct Document {
    rom_name: String,
    source: Layout,
    layout: Arc<Layout>,
    change: Change,
}

pub struct Desk {
    layouts: Layouts,
    notices: Notices,
    slot: u8,
    max_rows: usize,
    editing: bool,
    fitting: bool,
    delete_on_reset: bool,
    document: Option<Document>,
    room: Option<Membership>,
    others: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    LoggingIn,
    MustClear,
    Sharing,
}

struct Membership {
    room: Room,
    rom_name: String,
    rom_checksum: u16,
    paused: Option<String>,
    phase: Phase,
    received: Vec<Vec<u8>>,
}

fn trimmed(layout: &Layout) -> Layout {
    let mut layout = layout.clone();
    layout.trim();
    layout
}

impl Desk {
    pub fn new(layouts: Layouts, notices: Notices) -> Self {
        let max_rows = Options::default().max_rows;
        Self {
            layouts,
            notices,
            slot: 0,
            max_rows,
            editing: false,
            fitting: false,
            delete_on_reset: false,
            document: None,
            room: None,
            others: Vec::new(),
        }
    }

    fn arrange(&self, source: &Layout) -> Arc<Layout> {
        let mut layout = if self.editing || self.fitting { source.fitted() } else { source.clone() };
        if self.editing {
            layout.prepare_for_edit();
        } else {
            layout.trim();
        }
        Arc::new(layout)
    }

    fn set_layout(&mut self, layout: Layout, change: Change) {
        let shown = self.arrange(&layout);
        if let Some(document) = &mut self.document {
            (document.source, document.layout, document.change) = (layout, shown, change);
        }
    }

    fn arrange_again(&mut self) {
        if let Some(document) = &self.document {
            self.set_layout(document.source.clone(), document.change);
        }
    }

    fn open_for<M>(&mut self, session: &Session<M>) {
        let keep = self.document.as_ref().is_some_and(|document| match document.change {
            Change::None => false,
            Change::Chosen => document.rom_name == session.rom_name,
            Change::Edited => true,
        });
        if !keep {
            let source = session.found_layout.clone().unwrap_or_default();
            let layout = self.arrange(&source);
            self.document = Some(Document { rom_name: session.rom_name.clone(), source, layout, change: Change::None });
        }
    }

    fn change_layout(&mut self, edit: impl FnOnce(&mut Layout) -> Result<(), String>) -> Result<(), String> {
        let Some(document) = &self.document else { return Ok(()) };
        let mut layout = (*document.layout).clone();
        edit(&mut layout)?;
        if trimmed(&layout) == trimmed(&document.layout) {
            self.arrange_again();
        } else {
            self.set_layout(layout, Change::Edited);
        }
        Ok(())
    }

    fn save(&mut self, path: Option<PathBuf>) -> Result<(), String> {
        let Some(document) = &mut self.document else { return Ok(()) };
        let own = path.is_none();
        let path = path.or_else(|| self.layouts.own_path(&document.rom_name));
        let path = path.ok_or("This hack has no usable name. Use Save As instead.")?;
        layouts::write(&path, &document.layout)?;
        document.change = if own { Change::None } else { Change::Chosen };
        Ok(())
    }

    fn load(&mut self) -> Result<(), String> {
        let Some(document) = &self.document else { return Ok(()) };
        let layout = self.layouts.load(&document.rom_name)?;
        let layout = layout.ok_or_else(|| {
            format!("There is no layout for {}. Use Load From to open one from a file.", document.rom_name)
        })?;
        self.set_layout(layout, Change::None);
        Ok(())
    }

    fn obey<M: N64Memory>(&mut self, command: Command, session: Option<&Session<M>>) -> Result<(), String> {
        match command {
            Command::PickFile(slot) => self.slot = slot,
            Command::Scroll(_) | Command::ResetHighlight => {}
            Command::SetMaxRows(rows) => self.max_rows = rows,
            Command::SetEditing(editing) => {
                self.editing = editing;
                self.arrange_again();
            }
            Command::SetFitting(fitting) => {
                self.fitting = fitting;
                self.arrange_again();
            }
            Command::Edit(edit) => self.change_layout(edit)?,
            Command::IconsFromGame => {
                let icon = session.ok_or("No game is running.")?.star_icon()?;
                self.change_layout(|layout| {
                    layout.icons = Icons::replaced(&icon);
                    Ok(())
                })?;
            }
            Command::LoadLayout => self.load()?,
            Command::LoadDefaultLayout => self.set_layout(Layout::default(), Change::Chosen),
            Command::OpenLayout(path) => self.set_layout(layouts::read(&path)?, Change::Chosen),
            Command::SaveLayout => self.save(None)?,
            Command::SaveLayoutAs(path) => self.save(Some(path))?,
            Command::EditSave { target, edit } => {
                let session = session.filter(|session| session.number == target.session).ok_or(GAME_CLOSED)?;
                let edited = session.location.edit(&session.memory, target.slot, edit, &session.layout);
                edited.map_err(|error| error.to_string())?;
            }
            Command::Warp { target, warp } => {
                let session = session.filter(|session| session.number == target.session).ok_or(GAME_CLOSED)?;
                session.location.warp(&session.memory, warp).map_err(|error| error.to_string())?;
            }
            Command::Join(room) => {
                let session = session.ok_or("No game is running.")?;
                if !session.memory.can_write() {
                    return Err("The game cannot be changed, so no room can be joined.".to_owned());
                }
                self.room = Some(Membership {
                    room,
                    rom_name: session.rom_name.clone(),
                    rom_checksum: session.rom_checksum,
                    paused: None,
                    phase: Phase::LoggingIn,
                    received: Vec::new(),
                });
            }
            Command::LeaveRoom => self.room = None,
            Command::ForgetOthers => self.others.clear(),
            Command::SetDeleteOnReset(delete) => self.delete_on_reset = delete,
            Command::LeaveLayout { save: true } => self.save(None)?,
            Command::LeaveLayout { save: false } => {
                if let Some(document) = &mut self.document {
                    document.change = Change::None;
                }
            }
        }
        Ok(())
    }

    fn handle<M: N64Memory>(&mut self, command: Command, session: Option<&mut Session<M>>) {
        let rows = if let Command::Scroll(rows) = command { rows } else { 0 };
        if let Err(error) = self.obey(command, session.as_deref()) {
            self.notices.send_replace(error);
        }
        if let Some(session) = session {
            self.show(session, rows);
        }
    }

    fn show<M: N64Memory>(&mut self, session: &mut Session<M>, scrolled: i32) {
        if self.document.as_ref().is_none_or(|document| document.rom_name != session.rom_name) {
            self.open_for(session);
        }
        if let Some(document) = &self.document {
            session.layout = document.layout.clone();
        }
        session.window.rows = self.max_rows;
        session.scroll(scrolled);
        session.last_star.reset();
    }

    async fn room_event(&mut self) -> RoomEvent {
        match &mut self.room {
            Some(membership) => membership.room.next().await,
            None => std::future::pending().await,
        }
    }

    fn hear(&mut self, event: RoomEvent) {
        let Some(membership) = &mut self.room else { return };
        match event {
            RoomEvent::Joined => membership.phase = Phase::MustClear,
            RoomEvent::Received(file) => membership.received.push(file),
            RoomEvent::Refused(why) => {
                self.room = None;
                self.notices.send_replace(why);
            }
        }
    }

    fn remember_others(&mut self, gained: &[u8]) {
        self.others.resize(self.others.len().max(gained.len()), 0);
        self.others.iter_mut().zip(gained).for_each(|(theirs, gained)| *theirs |= gained);
    }

    fn downloaded<M: N64Memory>(&mut self, layout: Layout, session: &mut Session<M>) {
        session.found_layout = Some(layout);
        if self.document.as_ref().is_some_and(|document| document.change == Change::None) {
            self.open_for(session);
            self.show(session, 0);
        }
    }
}

pub struct Session<M> {
    number: u64,
    project64: Option<Project64>,
    memory: M,
    location: SaveLocation,
    rom: Rom,
    rom_name: String,
    rom_checksum: u16,
    found_layout: Option<Layout>,
    layout: Arc<Layout>,
    window: Window,
    last_star: LastStar,
    shared: Option<SaveFile>,
    totals: Option<((u8, u8, u8), Totals)>,
}

impl<M> Session<M> {
    pub fn new(memory: M, location: SaveLocation, rom: Rom, rom_checksum: u16, layout: Option<Layout>) -> Self {
        Self {
            number: 0,
            project64: None,
            memory,
            location,
            rom_name: rom.name(),
            rom,
            rom_checksum,
            found_layout: layout,
            layout: Arc::default(),
            window: Window { first_row: 0, rows: 0 },
            last_star: LastStar::default(),
            shared: None,
            totals: None,
        }
    }

    pub fn in_project64(self, project64: Option<Project64>) -> Self {
        Self { project64, ..self }
    }

    fn scroll(&mut self, rows: i32) {
        let end = self.layout.height().saturating_sub(self.window.rows);
        self.window.first_row = self.window.first_row.saturating_add_signed(rows as isize).min(end);
    }

    fn collectables(&mut self, play: &Play) -> Collectables {
        let place = (play.level, play.area, play.selected_star);
        let totals = match self.totals {
            Some((known, totals)) if known == place => totals,
            _ => self.rom.totals(play.level, play.area, play.selected_star),
        };
        self.totals = Some((place, totals));
        Collectables::new(play, totals)
    }
}

impl<M: N64Memory> Session<M> {
    fn star_icon(&self) -> Result<Icon, String> {
        if self.location.is_decomp() {
            return Err("Cannot extract assets from decomp ROM...".to_owned());
        }
        let texture = snapshot::star_texture(&self.memory).map_err(|error| error.to_string())?;
        Ok(Icon::from_rgba16(&texture))
    }

    fn delete_after_reset(&self, desk: &mut Desk, play: Option<Play>) {
        let starting = play.is_some_and(|play| RESET_TIMER.contains(&play.timer));
        if !desk.delete_on_reset || !starting || self.location.is_decomp() {
            return;
        }
        if let Err(error) = self.location.clear(&self.memory, desk.slot) {
            desk.delete_on_reset = false;
            desk.notices
                .send_replace(format!("The file cannot be deleted, so \"Delete file on reset\" is now off: {error}"));
        }
    }

    fn share(&mut self, desk: &mut Desk, save: &mut SaveFile) -> Result<(), EditError> {
        let Some(membership) = &mut desk.room else { return Ok(()) };
        // Unlike C#, stars never travel between different hacks
        let paused = if membership.rom_name != self.rom_name {
            Some(format!("This room is for {}.", membership.rom_name))
        } else if membership.rom_checksum != self.rom_checksum {
            Some(format!("This room is for another version of {}.", membership.rom_name))
        } else if !self.memory.can_write() {
            Some("The game cannot be changed.".to_owned())
        } else {
            None
        };
        if membership.paused != paused {
            if let Some(why) = &paused {
                desk.notices.send_replace(format!("Sharing stars is paused. {why}"));
            }
            membership.paused = paused;
        }
        if membership.paused.is_some() || membership.phase == Phase::LoggingIn {
            return Ok(());
        }
        if membership.phase == Phase::MustClear {
            self.location.edit(&self.memory, desk.slot, SaveEdit::Clear, &self.layout)?;
            membership.phase = Phase::Sharing;
            *save = SaveFile::empty(save.bytes().len());
            self.shared = None;
        }
        if self.shared.as_ref() != Some(save) {
            membership.room.send(save.bytes());
        }
        let mut gained = Vec::new();
        for file in std::mem::take(&mut membership.received) {
            let (merged, merge) = self.location.merge(&self.memory, desk.slot, &file, &self.layout)?;
            if merge.sender_is_behind {
                membership.room.send(merged.bytes());
            }
            *save = merged;
            gained.push(merge.gained);
        }
        self.shared = Some(save.clone());
        gained.iter().for_each(|gained| desk.remember_others(gained));
        Ok(())
    }

    fn tick(&mut self, desk: &mut Desk) -> Result<Option<Display>, SnapshotError> {
        let snapshot = Snapshot::capture(&self.memory, &self.location, Some(&self.rom), desk.slot)?;
        let Some(mut snapshot) = snapshot else { return Ok(None) };
        if snapshot.rom_checksum != self.rom_checksum {
            return Err(SnapshotError::HackChanged);
        }
        match self.share(desk, &mut snapshot.save) {
            Ok(()) => {}
            Err(EditError::Read(error)) => return Err(error.into()),
            Err(error) => {
                desk.room = None;
                desk.notices.send_replace(format!("The room was left: {error}"));
            }
        }
        self.delete_after_reset(desk, snapshot.play);
        self.last_star.update(&self.layout, self.window, &snapshot.save);
        let layout_of = desk.document.as_ref().map(|document| document.rom_name.clone()).unwrap_or_default();
        Ok(Some(Display {
            layout: self.layout.clone(),
            from_parallel_launcher: desk
                .document
                .as_ref()
                .is_some_and(|document| document.source.arrangement == Arrangement::ParallelLauncher),
            other_hack_waits: layout_of != self.rom_name,
            layout_of,
            rom_name: self.rom_name.clone(),
            save: snapshot.save,
            others: desk.others.clone(),
            sharing_paused: desk.room.as_ref().and_then(|membership| membership.paused.clone()),
            target: Target { session: self.number, slot: desk.slot },
            collectables: snapshot.play.map(|play| self.collectables(&play)).unwrap_or_default(),
            level: snapshot.play.map(|play| play.level),
            last_star: self.last_star.clone(),
            first_row: self.window.first_row,
            decomp: self.location.is_decomp(),
            project64: self.project64,
            can_write: self.memory.can_write(),
            delete_on_reset: desk.delete_on_reset,
        }))
    }
}

pub async fn run<M, A, D, F>(
    attach: A,
    download: D,
    mut desk: Desk,
    mut commands: mpsc::UnboundedReceiver<Command>,
    states: watch::Sender<State>,
) where
    D: Fn(String) -> F,
    F: Future<Output = Option<Layout>>,
    M: N64Memory + Send + 'static,
    A: Fn(&watch::Sender<State>) -> Option<Session<M>> + Clone + Send + 'static,
{
    for number in 1.. {
        let mut session = tokio::select! {
            session = search(&attach, &states) => session,
            () = wait_for_close::<M>(&mut commands, &mut desk) => return,
        };
        session.number = number;
        desk.open_for(&session);
        desk.show(&mut session, 0);
        let download = session.found_layout.is_none().then(|| download(session.rom_name.clone()));
        let mut downloading = download.is_some();
        let downloaded = async {
            match download {
                Some(download) => download.await,
                None => None,
            }
        };
        tokio::pin!(downloaded);
        let mut ticks = interval(TICK);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = ticks.tick() => match session.tick(&mut desk) {
                    Ok(Some(display)) => publish(&states, State::Display(Box::new(display))),
                    Ok(None) => {}
                    Err(_) => break,
                },
                layout = &mut downloaded, if downloading => {
                    downloading = false;
                    if let Some(layout) = layout {
                        desk.downloaded(layout, &mut session);
                        ticks.reset_immediately();
                    }
                }
                event = desk.room_event() => desk.hear(event),
                command = commands.recv() => {
                    let Some(command) = command else { return };
                    desk.handle(command, Some(&mut session));
                    ticks.reset_immediately();
                }
            }
        }
        publish(&states, Intro::default().into());
    }
}

async fn search<M, A>(attach: &A, states: &watch::Sender<State>) -> Session<M>
where
    M: Send + 'static,
    A: Fn(&watch::Sender<State>) -> Option<Session<M>> + Clone + Send + 'static,
{
    loop {
        let (attach, states) = (attach.clone(), states.clone());
        if let Ok(Some(session)) = tokio::task::spawn_blocking(move || attach(&states)).await {
            return session;
        }
        sleep(SEARCH_PAUSE).await;
    }
}

async fn wait_for_close<M: N64Memory>(commands: &mut mpsc::UnboundedReceiver<Command>, desk: &mut Desk) {
    loop {
        tokio::select! {
            event = desk.room_event() => desk.hear(event),
            command = commands.recv() => match command {
                Some(command) => desk.handle::<M>(command, None),
                None => return,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use stardisplay_core::layout::{Line, Side, StarData};
    use stardisplay_core::memory::{ReadError, WriteError};
    use tokio::time::timeout;

    use super::*;

    const TIMER: u32 = 0x32_d580;
    const SAVES: u32 = 0x20_7700;
    const CODE: u32 = 0x1000;
    const CHECKSUM: u32 = 0x10;
    const READ_ONLY: u32 = 0xffff_fff0;
    const FIRST_COURSE: u32 = 12;

    #[derive(Clone)]
    struct Game(Arc<Mutex<Option<HashMap<u32, u32>>>>);

    impl Game {
        fn new() -> Self {
            let game = Self(Arc::default());
            game.start();
            game
        }

        fn start(&self) {
            self.start_as("");
        }

        fn start_as(&self, name: &str) {
            let mut memory = HashMap::from([(TIMER, 1000), (CODE, 0xc0de)]);
            let name = format!("{name:<20}");
            let words = name.as_bytes().as_chunks().0.iter().map(|word| u32::from_be_bytes(*word));
            memory.extend((0x20..).step_by(4).zip(words));
            *self.0.lock().unwrap() = Some(memory);
        }

        fn exit(&self) {
            *self.0.lock().unwrap() = None;
        }

        fn set(&self, addr: u32, value: u32) {
            self.0.lock().unwrap().as_mut().unwrap().insert(addr, value);
        }

        fn rom(&self) -> Rom {
            let mut words = vec![0; 16];
            self.read_rom(0, &mut words).unwrap();
            Rom::new(words.iter().flat_map(|word| word.to_be_bytes()).collect())
        }

        fn attach(&self, layout: Option<Layout>) -> Option<Session<Self>> {
            self.0.lock().unwrap().as_ref()?;
            let location = SaveLocation {
                buffer: SAVES,
                buffer_size: 0x200,
                copy_size: 0x38,
                code_addr: CODE,
                code: vec![0xc0de],
            };
            let checksum = self.0.lock().unwrap().as_ref()?.get(&CHECKSUM).copied().unwrap_or(0);
            Some(Session::new(self.clone(), location, self.rom(), checksum as u16, layout))
        }
    }

    impl N64Memory for Game {
        fn read_ram(&self, addr: u32, out: &mut [u32]) -> Result<(), ReadError> {
            let game = self.0.lock().unwrap();
            let words = game.as_ref().ok_or(ReadError { addr })?;
            for (word, addr) in out.iter_mut().zip((addr..).step_by(4)) {
                *word = words.get(&addr).copied().unwrap_or(0);
            }
            Ok(())
        }

        fn read_rom(&self, addr: u32, out: &mut [u32]) -> Result<(), ReadError> {
            self.read_ram(addr, out)
        }

        fn write_ram(&self, addr: u32, words: &[u32]) -> Result<(), WriteError> {
            let mut game = self.0.lock().unwrap();
            let game = game.as_mut().filter(|game| !game.contains_key(&READ_ONLY)).ok_or(WriteError { addr })?;
            game.extend((addr..).step_by(4).zip(words.iter().copied()));
            Ok(())
        }
    }

    struct App {
        game: Game,
        commands: Option<mpsc::UnboundedSender<Command>>,
        states: watch::Receiver<State>,
        notices: watch::Receiver<String>,
        task: tokio::task::JoinHandle<()>,
    }

    impl App {
        fn start() -> Self {
            Self::start_with(Some(Layout::default()), |_| async { panic!("nothing to download") })
        }

        fn start_with<D, F>(layout: Option<Layout>, download: D) -> Self
        where
            D: Fn(String) -> F + Send + 'static,
            F: Future<Output = Option<Layout>> + Send + 'static,
        {
            let game = Game::new();
            let (commands, receiver) = mpsc::unbounded_channel();
            let (sender, states) = watch::channel(Intro::default().into());
            let (notice_sender, notices) = watch::channel(String::new());
            let folder = std::env::temp_dir().join(format!("stardisplay-session-test-{}", std::process::id()));
            let desk = Desk::new(Layouts::new(&folder), notice_sender);
            let attached = game.clone();
            let task =
                tokio::spawn(run(move |_: &_| attached.attach(layout.clone()), download, desk, receiver, sender));
            Self { game, commands: Some(commands), states, notices, task }
        }

        fn send(&self, command: Command) {
            self.commands.as_ref().unwrap().send(command).unwrap();
        }

        async fn wait(&mut self, wanted: impl Fn(&Display) -> bool) -> Display {
            let wanted = |state: &State| matches!(state, State::Display(display) if wanted(display));
            let state = timeout(Duration::from_secs(10), self.states.wait_for(wanted)).await;
            match state.expect("the state never came").unwrap().clone() {
                State::Display(display) => *display,
                State::Intro { .. } => unreachable!(),
            }
        }

        async fn wait_for_intro(&mut self) {
            let intro = self.states.wait_for(|state| matches!(state, State::Intro { .. }));
            timeout(Duration::from_secs(10), intro).await.expect("the intro never came").unwrap();
        }
    }

    #[tokio::test(start_paused = true)]
    async fn attaches_again_after_the_emulator_exits() {
        let mut app = App::start();
        app.wait(|_| true).await;
        app.send(Command::PickFile(2));
        app.wait(|display| display.target.slot == 2).await;
        app.game.exit();
        app.wait_for_intro().await;
        app.game.start();
        app.wait(|display| display.target.slot == 2).await;
    }

    #[tokio::test(start_paused = true)]
    async fn another_hack_returns_to_the_intro() {
        let mut app = App::start();
        app.wait(|_| true).await;
        app.game.set(CODE, 0);
        app.wait_for_intro().await;
    }

    #[tokio::test(start_paused = true)]
    async fn another_checksum_starts_a_new_session() {
        let mut app = App::start();
        let first = app.wait(|_| true).await.target.session;
        app.game.set(CHECKSUM, 1);
        app.wait(|display| display.target.session == first + 1).await;
    }

    #[tokio::test(start_paused = true)]
    async fn the_display_stays_while_the_game_restarts() {
        let mut app = App::start();
        app.wait(|_| true).await;
        app.states.mark_unchanged();
        app.game.set(TIMER, 0);
        sleep(TICK * 5).await;
        assert!(!app.states.has_changed().unwrap());
    }

    #[tokio::test(start_paused = true)]
    async fn unchanged_games_publish_nothing() {
        let mut app = App::start();
        app.wait(|_| true).await;
        app.states.mark_unchanged();
        app.game.set(TIMER, 2000);
        sleep(TICK * 5).await;
        assert!(!app.states.has_changed().unwrap());
    }

    #[tokio::test(start_paused = true)]
    async fn every_command_forgets_the_last_star() {
        for command in [Command::ResetHighlight, Command::Scroll(1), Command::PickFile(0)] {
            let mut app = App::start();
            let first = app.wait(|_| true).await;
            app.game.set(SAVES + FIRST_COURSE, 0x0100_0000);
            let collected = app.wait(|display| display.save.byte(FIRST_COURSE) == 1).await;
            assert_ne!(first.last_star, collected.last_star);
            app.send(command);
            let mut fresh = LastStar::default();
            let window = Window { first_row: 0, rows: 30 };
            fresh.update(&collected.layout, window, &collected.save);
            app.wait(|display| display.last_star == fresh).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_default_layout_is_shown_until_the_download_is_done() {
        let mut app = App::start_with(None, |_| async {
            sleep(Duration::from_secs(5)).await;
            Some(Layout { stars_shown: 5, ..Layout::default() })
        });
        assert_eq!(*app.wait(|_| true).await.layout, Layout::default());
        app.game.set(SAVES + FIRST_COURSE, 0x0100_0000);
        let waiting = app.wait(|display| display.save.byte(FIRST_COURSE) == 1).await;
        assert_eq!(*waiting.layout, Layout::default());
        app.wait(|display| display.layout.stars_shown == 5).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_download_is_tried_again_only_in_the_next_session() {
        let tries = Arc::new(Mutex::new(0));
        let counted = tries.clone();
        let mut app = App::start_with(None, move |_| {
            *counted.lock().unwrap() += 1;
            async { None }
        });
        app.wait(|_| true).await;
        sleep(Duration::from_secs(60)).await;
        assert_eq!(*tries.lock().unwrap(), 1);
        app.game.exit();
        app.wait_for_intro().await;
        app.game.start();
        app.wait(|_| true).await;
        sleep(TICK).await;
        assert_eq!(*tries.lock().unwrap(), 2);
    }

    fn relabel(text: &'static str) -> Command {
        Command::Edit(Box::new(move |layout| {
            layout.set_line(Side::Left, 0, Line::Text(text.to_owned()));
            Ok(())
        }))
    }

    fn title(display: &Display) -> String {
        match display.layout.line(Side::Left, 0) {
            Some(Line::Text(text)) => text,
            other => panic!("{other:?}"),
        }
    }

    impl App {
        async fn restart_as(&mut self, name: &str) {
            self.game.exit();
            self.wait_for_intro().await;
            self.game.start_as(name);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn edits_survive_the_emulator_closing() {
        let mut app = App::start();
        app.wait(|_| true).await;
        app.send(relabel("Mine"));
        app.wait(|display| title(display) == "Mine").await;
        app.restart_as("").await;
        let display = app.wait(|_| true).await;
        assert_eq!((title(&display).as_str(), display.other_hack_waits), ("Mine", false));
    }

    #[tokio::test(start_paused = true)]
    async fn another_hack_asks_before_edits_are_dropped() {
        let mut app = App::start();
        app.wait(|_| true).await;
        app.restart_as("First").await;
        app.wait(|display| display.layout_of == "First").await;
        app.send(relabel("Mine"));
        app.wait(|display| title(display) == "Mine").await;
        app.restart_as("Second").await;
        let display = app.wait(|_| true).await;
        assert_eq!((display.layout_of.as_str(), title(&display).as_str()), ("First", "Mine"));
        assert!(display.other_hack_waits);
        app.send(Command::LeaveLayout { save: false });
        let display = app.wait(|display| !display.other_hack_waits).await;
        assert_eq!((display.layout_of.as_str(), title(&display).as_str()), ("Second", "Main Courses"));
    }

    #[tokio::test(start_paused = true)]
    async fn a_late_download_does_not_replace_edits() {
        let mut app = App::start_with(None, |_| async {
            sleep(Duration::from_secs(5)).await;
            Some(Layout { stars_shown: 5, ..Layout::default() })
        });
        app.wait(|_| true).await;
        app.send(relabel("Mine"));
        app.wait(|display| title(display) == "Mine").await;
        sleep(Duration::from_secs(20)).await;
        let State::Display(display) = app.states.borrow().clone() else { panic!() };
        assert_eq!(title(&display), "Mine");
    }

    #[tokio::test(start_paused = true)]
    async fn failures_are_told_and_change_nothing() {
        let mut app = App::start();
        let before = app.wait(|_| true).await;
        for command in [
            Command::OpenLayout("/nonexistent/a.jsml".into()),
            Command::SaveLayoutAs(std::env::current_exe().unwrap().join("a.jsml")),
            Command::SaveLayout,
            Command::Edit(Box::new(|layout| {
                layout.groups.clear();
                Err("no".to_owned())
            })),
        ] {
            app.send(command);
            timeout(Duration::from_secs(1), app.notices.changed()).await.expect("nothing was told").unwrap();
            assert!(!app.notices.borrow_and_update().is_empty());
        }
        sleep(TICK * 2).await;
        let State::Display(after) = app.states.borrow().clone() else { panic!() };
        assert_eq!(after.layout, before.layout);
    }

    #[tokio::test(start_paused = true)]
    async fn edit_mode_adds_a_blank_line_without_counting_as_an_edit() {
        let mut app = App::start();
        let height = app.wait(|_| true).await.layout.height();
        app.send(Command::SetEditing(true));
        app.wait(|display| display.layout.height() == height + 1).await;
        app.restart_as("Other").await;
        let display = app.wait(|display| display.layout_of == "Other").await;
        assert_eq!(display.layout.height(), height + 1);
        app.send(Command::SetEditing(false));
        app.wait(|display| display.layout.height() == height).await;
    }

    #[tokio::test(start_paused = true)]
    async fn the_row_limit_reaches_the_session() {
        let mut app = App::start();
        app.wait(|_| true).await;
        app.send(Command::SetMaxRows(4));
        app.send(Command::Scroll(100));
        app.wait(|display| display.first_row == display.layout.height() - 4).await;
    }

    fn collect(target: Target) -> Command {
        Command::EditSave { target, edit: SaveEdit::ToggleStars(StarData { offset: FIRST_COURSE, mask: 0b10 }) }
    }

    #[tokio::test(start_paused = true)]
    async fn stars_are_given_in_the_file_that_was_clicked() {
        let mut app = App::start();
        let target = app.wait(|_| true).await.target;
        app.send(Command::PickFile(1));
        app.send(collect(target));
        app.wait(|display| display.target.slot == 1 && display.save.byte(FIRST_COURSE) == 0).await;
        app.send(Command::PickFile(0));
        app.wait(|display| display.save.byte(FIRST_COURSE) == 0b10).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_late_click_never_reaches_another_emulator() {
        let mut app = App::start();
        let old = app.wait(|_| true).await.target;
        app.restart_as("").await;
        let new = app.wait(|_| true).await.target;
        assert_ne!(old, new);
        app.send(collect(old));
        timeout(Duration::from_secs(1), app.notices.changed()).await.expect("nothing was told").unwrap();
        app.send(collect(new));
        app.wait(|display| display.save.byte(FIRST_COURSE) == 0b10).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_reset_clears_the_picked_file_when_asked_to() {
        let mut app = App::start();
        app.game.set(SAVES + FIRST_COURSE, 0x0100_0000);
        app.wait(|display| display.save.byte(FIRST_COURSE) == 1).await;
        app.game.set(TIMER, 100);
        sleep(TICK * 4).await;
        app.game.set(TIMER, 1000);
        app.send(Command::SetDeleteOnReset(true));
        sleep(TICK * 4).await;
        app.wait(|display| display.delete_on_reset && display.save.byte(FIRST_COURSE) == 1).await;
        for timer in [59, 201] {
            app.game.set(TIMER, timer);
            sleep(TICK * 4).await;
            assert_eq!(app.wait(|_| true).await.save.byte(FIRST_COURSE), 1);
        }
        app.game.set(TIMER, 60);
        app.wait(|display| display.save.byte(FIRST_COURSE) == 0).await;
    }

    #[tokio::test(start_paused = true)]
    async fn deleting_turns_itself_off_when_it_fails() {
        let mut app = App::start();
        app.game.set(READ_ONLY, 1);
        app.game.set(TIMER, 100);
        app.send(Command::SetDeleteOnReset(true));
        timeout(Duration::from_secs(1), app.notices.changed()).await.expect("nothing was told").unwrap();
        app.wait(|display| !display.delete_on_reset).await;
    }

    async fn posted(files: &mut watch::Receiver<Vec<u8>>) -> Vec<u8> {
        timeout(Duration::from_secs(1), files.changed()).await.expect("nothing was sent").unwrap();
        files.borrow_and_update().clone()
    }

    fn file_with(stars: u8) -> Vec<u8> {
        let mut file = vec![0; 0x70];
        file[FIRST_COURSE as usize] = stars;
        file
    }

    #[tokio::test(start_paused = true)]
    async fn a_room_replaces_the_file_and_shares_stars() {
        let mut app = App::start();
        app.game.set(SAVES + FIRST_COURSE, 0x0100_0000);
        app.wait(|display| display.save.byte(FIRST_COURSE) == 1).await;
        let (room, events, mut files) = Room::fake();
        app.send(Command::Join(room));
        sleep(TICK * 4).await;
        assert!(!files.has_changed().unwrap(), "the old file must not reach the room");
        events.send(RoomEvent::Joined).unwrap();
        app.wait(|display| display.save.byte(FIRST_COURSE) == 0).await;
        assert_eq!(posted(&mut files).await, file_with(0));

        events.send(RoomEvent::Received(file_with(0b110))).unwrap();
        let display = app.wait(|display| display.save.byte(FIRST_COURSE) == 0b110).await;
        assert_eq!(display.others, file_with(0b110));
        sleep(TICK * 4).await;
        assert!(!files.has_changed().unwrap(), "the room already knows these stars");

        app.game.set(SAVES + FIRST_COURSE, 0x0700_0000);
        assert_eq!(posted(&mut files).await, file_with(0b111));
        events.send(RoomEvent::Received(file_with(0b1000))).unwrap();
        assert_eq!(posted(&mut files).await, file_with(0b1111));
        assert_eq!(app.wait(|display| display.save.byte(FIRST_COURSE) == 0b1111).await.others, file_with(0b1110));

        app.send(Command::ForgetOthers);
        app.wait(|display| display.others.is_empty()).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_room_outlives_the_emulator_but_not_its_hack() {
        let mut app = App::start();
        app.restart_as("First").await;
        app.wait(|_| true).await;
        let (room, events, mut files) = Room::fake();
        app.send(Command::Join(room));
        events.send(RoomEvent::Joined).unwrap();
        posted(&mut files).await;
        app.restart_as("Second").await;
        app.game.set(SAVES + FIRST_COURSE, 0x0100_0000);
        events.send(RoomEvent::Received(file_with(0b10))).unwrap();
        sleep(SEARCH_PAUSE * 3).await;
        let display = app.wait(|display| display.save.byte(FIRST_COURSE) == 1).await;
        assert_eq!(display.sharing_paused.as_deref(), Some("This room is for First."));
        assert_eq!(*app.notices.borrow_and_update(), "Sharing stars is paused. This room is for First.");
        assert!(!files.has_changed().unwrap());

        app.restart_as("First").await;
        let display = app.wait(|display| display.save.byte(FIRST_COURSE) == 0b10).await;
        assert_eq!(display.sharing_paused, None);
        assert_eq!(posted(&mut files).await, file_with(0));
        assert!(!app.notices.has_changed().unwrap());
    }

    #[tokio::test(start_paused = true)]
    async fn hacks_of_the_same_name_do_not_share_a_room() {
        let mut app = App::start();
        app.wait(|_| true).await;
        let (room, events, mut files) = Room::fake();
        app.send(Command::Join(room));
        events.send(RoomEvent::Joined).unwrap();
        posted(&mut files).await;
        app.game.set(CHECKSUM, 0xbeef);
        app.game.set(SAVES + FIRST_COURSE, 0x0100_0000);
        events.send(RoomEvent::Received(file_with(0b10))).unwrap();
        let display = app.wait(|display| display.sharing_paused.is_some()).await;
        assert!(display.sharing_paused.unwrap().starts_with("This room is for another version of"));
        sleep(TICK * 4).await;
        app.wait(|display| display.save.byte(FIRST_COURSE) == 1).await;
        assert!(!files.has_changed().unwrap());

        app.game.set(CHECKSUM, 0);
        app.wait(|display| display.sharing_paused.is_none() && display.save.byte(FIRST_COURSE) == 0b11).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_refused_login_is_told_and_leaves_the_file_alone() {
        let mut app = App::start();
        app.game.set(SAVES + FIRST_COURSE, 0x0100_0000);
        app.wait(|display| display.save.byte(FIRST_COURSE) == 1).await;
        let (room, events, files) = Room::fake();
        app.send(Command::Join(room));
        events.send(RoomEvent::Refused("wrong password".to_owned())).unwrap();
        timeout(Duration::from_secs(1), app.notices.changed()).await.expect("nothing was told").unwrap();
        sleep(TICK * 4).await;
        app.wait(|display| display.save.byte(FIRST_COURSE) == 1).await;
        assert!(files.borrow().is_empty());
    }

    #[test]
    fn decomp_files_are_never_deleted() {
        let game = Game::new();
        let mut session = game.attach(None).unwrap();
        session.location.buffer = 0x4_b4a0;
        game.set(TIMER, 100);
        game.set(0x4_b4a0 + FIRST_COURSE, 0x0100_0000);
        let mut desk = Desk::new(Layouts::new(&std::env::temp_dir()), watch::channel(String::new()).0);
        desk.delete_on_reset = true;
        for _ in 0..2 {
            let display = session.tick(&mut desk).unwrap().unwrap();
            assert_eq!(display.save.byte(FIRST_COURSE), 1);
        }
    }

    #[test]
    fn scrolling_stops_at_both_ends() {
        let mut session = Game::new().attach(None).unwrap();
        session.layout = Arc::new(Layout::default());
        session.window.rows = 10;
        let end = session.layout.height() - 10;
        session.scroll(3);
        assert_eq!(session.window.first_row, 3);
        session.scroll(1000);
        assert_eq!(session.window.first_row, end);
        session.scroll(-1000);
        assert_eq!(session.window.first_row, 0);
    }

    #[tokio::test(start_paused = true)]
    async fn stops_when_the_window_closes() {
        for running in [true, false] {
            let mut app = App::start();
            app.wait(|_| true).await;
            if !running {
                app.game.exit();
                app.wait_for_intro().await;
            }
            app.commands = None;
            timeout(Duration::from_secs(10), app.task).await.expect("the task keeps running").unwrap();
        }
    }

    fn parallel_launcher() -> Layout {
        let text = r#"{"$schema":"https://parallel-launcher.ca/layout/advanced-01/schema.json",
            "groups":[{"name":"A","side":"top","courses":[{"name":"Long label",
            "data":[{"offset":12,"mask":3},{"offset":13,"mask":1}]}]}]}"#;
        Layout::parse(text).unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn a_parallel_launcher_layout_can_be_fitted_and_restored() {
        let source = parallel_launcher();
        let mut app = App::start_with(Some(source.clone()), |_| async { None });
        assert_eq!(*app.wait(|_| true).await.layout, source);
        app.send(Command::SetFitting(true));
        let fitted = app.wait(|display| *display.layout == source.fitted()).await;
        assert!(fitted.from_parallel_launcher);
        app.send(Command::SetFitting(false));
        app.wait(|display| *display.layout == source).await;
        app.send(Command::SetEditing(true));
        app.wait(|display| display.layout.arrangement == Arrangement::StarDisplay).await;
        app.send(Command::SetEditing(false));
        app.wait(|display| *display.layout == source).await;
    }

    #[tokio::test(start_paused = true)]
    async fn an_edited_parallel_launcher_layout_stays_fitted() {
        let source = parallel_launcher();
        let mut app = App::start_with(Some(source.clone()), |_| async { None });
        app.wait(|_| true).await;
        app.send(Command::SetEditing(true));
        app.send(Command::Edit(Box::new(|layout| {
            layout.toggle_star(Side::Left, 2, 1);
            Ok(())
        })));
        app.send(Command::SetEditing(false));
        let edited = app.wait(|display| !display.from_parallel_launcher).await;
        assert_eq!(edited.layout.star_total(), source.star_total() - 1);
    }
}
