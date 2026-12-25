use std::sync::Arc;
use std::time::Duration;

use stardisplay_core::layout::Layout;
use stardisplay_core::locate::SaveLocation;
use stardisplay_core::memory::N64Memory;
use stardisplay_core::rom::{Rom, Totals};
use stardisplay_core::save::SaveFile;
use stardisplay_core::scene::{Intro, LastStar, Options, Window};
use stardisplay_core::snapshot::{Collectables, Play, Snapshot, SnapshotError};
use tokio::sync::{mpsc, watch};
use tokio::time::{MissedTickBehavior, interval, sleep};

const TICK: Duration = Duration::from_millis(30);
const SEARCH_PAUSE: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    PickFile(u8),
    Scroll(i32),
    ResetHighlight,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Intro { intro: Intro, denied: bool },
    Display(Display),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    pub layout: Arc<Layout>,
    pub save: SaveFile,
    pub slot: u8,
    pub collectables: Collectables,
    pub level: Option<u8>,
    pub last_star: LastStar,
    pub first_row: usize,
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

pub struct Session<M> {
    memory: M,
    location: SaveLocation,
    rom: Rom,
    rom_checksum: u16,
    layout: Arc<Layout>,
    missing_layout: Option<String>,
    window: Window,
    last_star: LastStar,
    totals: Option<((u8, u8, u8), Totals)>,
}

impl<M: N64Memory> Session<M> {
    pub fn new(memory: M, location: SaveLocation, rom: Rom, rom_checksum: u16, layout: Option<Layout>) -> Self {
        Self {
            missing_layout: layout.is_none().then(|| rom.name()),
            memory,
            location,
            rom,
            rom_checksum,
            layout: Arc::new(layout.unwrap_or_default()),
            window: Window { first_row: 0, rows: Options::default().max_rows },
            last_star: LastStar::default(),
            totals: None,
        }
    }

    fn tick(&mut self, slot: u8) -> Result<Option<Display>, SnapshotError> {
        let Some(snapshot) = Snapshot::capture(&self.memory, &self.location, Some(&self.rom), slot)? else {
            return Ok(None);
        };
        if snapshot.rom_checksum != self.rom_checksum {
            return Err(SnapshotError::HackChanged);
        }
        self.last_star.update(&self.layout, self.window, &snapshot.save);
        Ok(Some(Display {
            layout: self.layout.clone(),
            save: snapshot.save,
            slot,
            collectables: snapshot.play.map(|play| self.collectables(&play)).unwrap_or_default(),
            level: snapshot.play.map(|play| play.level),
            last_star: self.last_star.clone(),
            first_row: self.window.first_row,
        }))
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

    fn use_layout(&mut self, layout: Layout) {
        self.layout = Arc::new(layout);
        self.last_star.reset();
        self.scroll(0);
    }

    fn scroll(&mut self, rows: i32) {
        let end = self.layout.height().saturating_sub(self.window.rows);
        self.window.first_row = self.window.first_row.saturating_add_signed(rows as isize).min(end);
    }
}

pub async fn run<M, A, D, F>(
    attach: A,
    download: D,
    mut commands: mpsc::UnboundedReceiver<Command>,
    states: watch::Sender<State>,
) where
    D: Fn(String) -> F,
    F: Future<Output = Option<Layout>>,
    M: N64Memory + Send + 'static,
    A: Fn(&watch::Sender<State>) -> Option<Session<M>> + Clone + Send + 'static,
{
    let mut slot = 0;
    loop {
        let mut session = tokio::select! {
            session = search(&attach, &states) => session,
            () = wait_for_close(&mut commands, &mut slot) => return,
        };
        let download = session.missing_layout.take().map(&download);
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
                _ = ticks.tick() => match session.tick(slot) {
                    Ok(Some(display)) => publish(&states, State::Display(display)),
                    Ok(None) => {}
                    Err(_) => break,
                },
                layout = &mut downloaded, if downloading => {
                    downloading = false;
                    if let Some(layout) = layout {
                        session.use_layout(layout);
                        ticks.reset_immediately();
                    }
                }
                command = commands.recv() => {
                    match command {
                        Some(Command::PickFile(picked)) => slot = picked,
                        Some(Command::Scroll(rows)) => session.scroll(rows),
                        Some(Command::ResetHighlight) => {}
                        None => return,
                    }
                    session.last_star.reset();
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

async fn wait_for_close(commands: &mut mpsc::UnboundedReceiver<Command>, slot: &mut u8) {
    while let Some(command) = commands.recv().await {
        if let Command::PickFile(picked) = command {
            *slot = picked;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use stardisplay_core::memory::ReadError;
    use tokio::time::timeout;

    use super::*;

    const TIMER: u32 = 0x32_d580;
    const SAVES: u32 = 0x20_7700;
    const CODE: u32 = 0x1000;
    const CHECKSUM: u32 = 0x10;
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
            *self.0.lock().unwrap() = Some(HashMap::from([(TIMER, 1000), (CODE, 0xc0de)]));
        }

        fn exit(&self) {
            *self.0.lock().unwrap() = None;
        }

        fn set(&self, addr: u32, value: u32) {
            self.0.lock().unwrap().as_mut().unwrap().insert(addr, value);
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
            Some(Session::new(self.clone(), location, Rom::new(Vec::new()), 0, layout))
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
    }

    struct App {
        game: Game,
        commands: Option<mpsc::UnboundedSender<Command>>,
        states: watch::Receiver<State>,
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
            let attached = game.clone();
            let task = tokio::spawn(run(move |_: &_| attached.attach(layout.clone()), download, receiver, sender));
            Self { game, commands: Some(commands), states, task }
        }

        fn send(&self, command: Command) {
            self.commands.as_ref().unwrap().send(command).unwrap();
        }

        async fn wait(&mut self, wanted: impl Fn(&Display) -> bool) -> Display {
            let wanted = |state: &State| matches!(state, State::Display(display) if wanted(display));
            let state = timeout(Duration::from_secs(10), self.states.wait_for(wanted)).await;
            match state.expect("the state never came").unwrap().clone() {
                State::Display(display) => display,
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
        app.wait(|display| display.slot == 2).await;
        app.game.exit();
        app.wait_for_intro().await;
        app.game.start();
        app.wait(|display| display.slot == 2).await;
    }

    #[tokio::test(start_paused = true)]
    async fn another_hack_returns_to_the_intro() {
        for (addr, value) in [(CODE, 0), (CHECKSUM, 1)] {
            let mut app = App::start();
            app.wait(|_| true).await;
            app.game.set(addr, value);
            app.wait_for_intro().await;
        }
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

    #[test]
    fn scrolling_stops_at_both_ends() {
        let mut session = Game::new().attach(None).unwrap();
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
}
