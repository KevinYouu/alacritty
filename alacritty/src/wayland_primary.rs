//! Primary selection on Wayland, separate from the `wl_data_device` owned by winit.

use std::collections::HashMap;
use std::ffi::c_void;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::io::AsRawFd;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender as ReplySender};
use std::thread::{self, JoinHandle};

use smithay_client_toolkit::primary_selection::PrimarySelectionManagerState;
use smithay_client_toolkit::primary_selection::device::{
    PrimarySelectionDevice, PrimarySelectionDeviceHandler,
};
use smithay_client_toolkit::primary_selection::selection::{
    PrimarySelectionSource, PrimarySelectionSourceHandler,
};
use smithay_client_toolkit::reexports::calloop::channel::{self, Channel};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle, PostAction};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client::backend::{Backend, ObjectId};
use smithay_client_toolkit::reexports::client::globals::{GlobalList, registry_queue_init};
use smithay_client_toolkit::reexports::client::protocol::wl_keyboard::{
    Event as WlKeyboardEvent, WlKeyboard,
};
use smithay_client_toolkit::reexports::client::protocol::wl_pointer::WlPointer;
use smithay_client_toolkit::reexports::client::protocol::wl_seat::WlSeat;
use smithay_client_toolkit::reexports::client::{Connection, Dispatch, Proxy, QueueHandle};
use smithay_client_toolkit::reexports::protocols::wp::primary_selection::zv1::client::{
    zwp_primary_selection_device_v1::ZwpPrimarySelectionDeviceV1,
    zwp_primary_selection_source_v1::ZwpPrimarySelectionSourceV1,
};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::pointer::{
    PointerData, PointerEvent, PointerEventKind, PointerHandler,
};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::{
    delegate_pointer, delegate_primary_selection, delegate_registry, delegate_seat,
    registry_handlers,
};

use smithay_client_toolkit::data_device_manager::WritePipe;

const MIME_TYPES: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

/// Handle to the primary-selection worker.
pub struct WaylandPrimary {
    commands: channel::Sender<Command>,
    replies: Receiver<io::Result<String>>,
    thread: Option<JoinHandle<()>>,
}

impl WaylandPrimary {
    /// Connect to the Wayland display used by winit.
    ///
    /// # Safety
    ///
    /// `display` must be a valid `wl_display` pointer that outlives this object.
    pub unsafe fn new(display: *mut c_void) -> Self {
        let (commands, receiver) = channel::channel();
        let (reply_tx, replies) = mpsc::channel();
        let display = display as usize;

        let thread = thread::spawn(move || {
            let display = display as *mut c_void;
            let backend = unsafe { Backend::from_foreign_display(display.cast()) };
            let connection = Connection::from_backend(backend);
            worker(connection, receiver, reply_tx);
        });

        Self { commands, replies, thread: Some(thread) }
    }

    pub fn load(&self) -> io::Result<String> {
        self.commands
            .send(Command::Load)
            .map_err(|_| io::Error::new(io::ErrorKind::NotConnected, "primary selection closed"))?;

        self.replies.recv().unwrap_or_else(|_| {
            Err(io::Error::new(io::ErrorKind::NotConnected, "primary selection closed"))
        })
    }

    pub fn store(&self, text: String) -> io::Result<()> {
        self.commands
            .send(Command::Store(text))
            .map_err(|_| io::Error::new(io::ErrorKind::NotConnected, "primary selection closed"))
    }
}

impl Drop for WaylandPrimary {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Exit);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

enum Command {
    Load,
    Store(String),
    Exit,
}

fn worker(
    connection: Connection,
    receiver: Channel<Command>,
    reply_tx: ReplySender<io::Result<String>>,
) {
    let (globals, event_queue) = match registry_queue_init(&connection) {
        Ok(data) => data,
        Err(err) => {
            let _ = reply_tx.send(Err(io::Error::other(err.to_string())));
            return;
        },
    };

    let mut event_loop = match EventLoop::<State>::try_new() {
        Ok(event_loop) => event_loop,
        Err(err) => {
            let _ = reply_tx.send(Err(err.into()));
            return;
        },
    };
    let loop_handle = event_loop.handle();

    let Some(mut state) =
        State::new(&globals, &event_queue.handle(), loop_handle.clone(), reply_tx)
    else {
        return;
    };

    let _ = loop_handle.insert_source(receiver, |event, _, state| {
        if let channel::Event::Msg(command) = event {
            match command {
                Command::Load => {
                    if let Err(err) = state.load() {
                        let _ = state.reply_tx.send(Err(err));
                    }
                },
                Command::Store(text) => state.store(text),
                Command::Exit => state.exit = true,
            }
        }
    });

    if WaylandSource::new(connection, event_queue).insert(loop_handle).is_err() {
        return;
    }

    loop {
        if event_loop.dispatch(None, &mut state).is_err() || state.exit {
            break;
        }
    }
}

struct SeatStateEntry {
    primary_device: Option<PrimarySelectionDevice>,
    keyboard: Option<WlKeyboard>,
    pointer: Option<WlPointer>,
    latest_serial: u32,
    has_focus: bool,
}

struct State {
    reply_tx: ReplySender<io::Result<String>>,
    registry_state: RegistryState,
    seat_state: SeatState,
    primary_selection_manager: PrimarySelectionManagerState,
    seats: HashMap<ObjectId, SeatStateEntry>,
    latest_seat: Option<ObjectId>,
    loop_handle: LoopHandle<'static, Self>,
    queue_handle: QueueHandle<Self>,
    sources: Vec<PrimarySelectionSource>,
    content: Rc<[u8]>,
    exit: bool,
}

impl State {
    fn new(
        globals: &GlobalList,
        queue_handle: &QueueHandle<Self>,
        loop_handle: LoopHandle<'static, Self>,
        reply_tx: ReplySender<io::Result<String>>,
    ) -> Option<Self> {
        let primary_selection_manager =
            PrimarySelectionManagerState::bind(globals, queue_handle).ok()?;
        let seat_state = SeatState::new(globals, queue_handle);

        Some(Self {
            reply_tx,
            registry_state: RegistryState::new(globals),
            seat_state,
            primary_selection_manager,
            seats: HashMap::new(),
            latest_seat: None,
            loop_handle,
            queue_handle: queue_handle.clone(),
            sources: Vec::new(),
            content: Rc::from([]),
            exit: false,
        })
    }

    fn store(&mut self, text: String) {
        let Some(seat_id) = self.latest_seat.clone() else { return };
        let Some(seat) = self.seats.get(&seat_id) else { return };
        if !seat.has_focus {
            return;
        }
        let Some(device) = seat.primary_device.as_ref() else { return };

        self.content = Rc::from(text.into_bytes());
        let source = self
            .primary_selection_manager
            .create_selection_source(&self.queue_handle, MIME_TYPES.iter());
        source.set_selection(device, seat.latest_serial);
        self.sources.push(source);
    }

    fn load(&mut self) -> io::Result<()> {
        let seat_id =
            self.latest_seat.clone().ok_or_else(|| io::Error::other("no seat available"))?;
        let seat = self.seats.get(&seat_id).ok_or_else(|| io::Error::other("active seat lost"))?;
        if !seat.has_focus {
            return Err(io::Error::other("client doesn't have focus"));
        }

        let offer = seat
            .primary_device
            .as_ref()
            .and_then(|device| device.data().selection_offer())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "primary selection is empty"))?;

        let mime = offer
            .with_mime_types(|types| {
                MIME_TYPES.iter().find(|mime| types.iter().any(|ty| ty == **mime)).copied()
            })
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "unsupported mime type"))?;

        let pipe = offer.receive(mime.to_owned())?;
        set_nonblocking(pipe.as_raw_fd())?;

        let mut content = Vec::new();
        let mut buffer = [0; 4096];
        let reply_tx = self.reply_tx.clone();
        self.loop_handle
            .insert_source(pipe, move |_, file, _| {
                let file = unsafe { file.get_mut() };
                match read_pipe(file, &mut content, &mut buffer) {
                    Ok(true) => {
                        let text = String::from_utf8_lossy(&content)
                            .replace("\r\n", "\n")
                            .replace('\r', "\n");
                        let _ = reply_tx.send(Ok(text));
                        PostAction::Remove
                    },
                    Ok(false) => PostAction::Continue,
                    Err(err) => {
                        let _ = reply_tx.send(Err(err));
                        PostAction::Remove
                    },
                }
            })
            .map_err(io::Error::other)?;

        Ok(())
    }
}

/// Read available data from a nonblocking pipe into `content`.
///
/// Returns `Ok(true)` once the pipe reached EOF, and `Ok(false)` when it would block first.
fn read_pipe(file: &mut File, content: &mut Vec<u8>, buffer: &mut [u8]) -> io::Result<bool> {
    loop {
        match file.read(buffer) {
            Ok(0) => return Ok(true),
            Ok(n) => content.extend_from_slice(&buffer[..n]),
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => return Ok(false),
            Err(err) => return Err(err),
        }
    }
}

fn set_nonblocking(fd: i32) -> io::Result<()> {
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    if unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl SeatHandler for State {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: WlSeat,
        capability: Capability,
    ) {
        let seat_id = seat.id();
        let entry = self.seats.entry(seat_id.clone()).or_insert_with(|| SeatStateEntry {
            primary_device: None,
            keyboard: None,
            pointer: None,
            latest_serial: 0,
            has_focus: false,
        });

        match capability {
            Capability::Keyboard => {
                if entry.primary_device.is_none() {
                    entry.primary_device =
                        Some(self.primary_selection_manager.get_selection_device(qh, &seat));
                }
                if entry.keyboard.is_none() {
                    entry.keyboard = Some(seat.get_keyboard(qh, seat_id));
                }
            },
            Capability::Pointer if entry.pointer.is_none() => {
                entry.pointer = self.seat_state.get_pointer(qh, &seat).ok();
            },
            _ => (),
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        seat: WlSeat,
        capability: Capability,
    ) {
        let Some(entry) = self.seats.get_mut(&seat.id()) else { return };
        match capability {
            Capability::Keyboard => {
                entry.primary_device = None;
                if let Some(keyboard) = entry.keyboard.take() {
                    keyboard.release();
                }
            },
            Capability::Pointer => {
                if let Some(pointer) = entry.pointer.take() {
                    pointer.release();
                }
            },
            _ => (),
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: WlSeat) {
        self.seats.remove(&seat.id());
    }
}

impl PointerHandler for State {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        pointer: &WlPointer,
        events: &[PointerEvent],
    ) {
        let seat_id = pointer.data::<PointerData>().unwrap().seat().id();
        let Some(seat) = self.seats.get_mut(&seat_id) else { return };

        let mut updated = false;
        for event in events {
            match event.kind {
                PointerEventKind::Press { serial, .. }
                | PointerEventKind::Release { serial, .. } => {
                    seat.latest_serial = serial;
                    updated = true;
                },
                _ => (),
            }
        }
        if updated {
            self.latest_seat = Some(seat_id);
        }
    }
}

impl PrimarySelectionDeviceHandler for State {
    fn selection(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &ZwpPrimarySelectionDeviceV1,
    ) {
    }
}

impl PrimarySelectionSourceHandler for State {
    fn send_request(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &ZwpPrimarySelectionSourceV1,
        mime: String,
        write_pipe: WritePipe,
    ) {
        if !MIME_TYPES.contains(&mime.as_str()) {
            return;
        }
        let contents = self.content.clone();
        if set_nonblocking(write_pipe.as_raw_fd()).is_err() {
            return;
        }

        let _ = self.loop_handle.insert_source(write_pipe, move |_, file, _| {
            let file = unsafe { file.get_mut() };
            let mut written = 0;
            loop {
                match file.write(&contents[written..]) {
                    Ok(0) => break PostAction::Remove,
                    Ok(n) => {
                        written += n;
                        if written == contents.len() {
                            break PostAction::Remove;
                        }
                    },
                    Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                        break PostAction::Continue;
                    },
                    Err(_) => break PostAction::Remove,
                }
            }
        });
    }

    fn cancelled(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        deleted: &ZwpPrimarySelectionSourceV1,
    ) {
        self.sources.retain(|source| source.inner() != deleted);
    }
}

impl Dispatch<WlKeyboard, ObjectId, State> for State {
    fn event(
        state: &mut State,
        _: &WlKeyboard,
        event: <WlKeyboard as Proxy>::Event,
        data: &ObjectId,
        _: &Connection,
        _: &QueueHandle<State>,
    ) {
        let Some(seat) = state.seats.get_mut(data) else { return };
        match event {
            WlKeyboardEvent::Key { serial, .. } | WlKeyboardEvent::Modifiers { serial, .. } => {
                seat.latest_serial = serial;
                state.latest_seat = Some(data.clone());
            },
            WlKeyboardEvent::Enter { serial, .. } => {
                seat.latest_serial = serial;
                seat.has_focus = true;
                state.latest_seat = Some(data.clone());
            },
            WlKeyboardEvent::Leave { .. } => {
                seat.latest_serial = 0;
                seat.has_focus = false;
            },
            _ => (),
        }
    }
}

impl ProvidesRegistryState for State {
    registry_handlers![SeatState];

    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
}

delegate_seat!(State);
delegate_pointer!(State);
delegate_primary_selection!(State);
delegate_registry!(State);

#[cfg(test)]
mod tests {
    use super::*;

    use std::os::unix::io::FromRawFd;

    #[test]
    fn read_pipe_preserves_data_until_eof() {
        let mut fds = [0; 2];
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let mut read = unsafe { File::from_raw_fd(fds[0]) };
        let mut write = unsafe { File::from_raw_fd(fds[1]) };
        set_nonblocking(fds[0]).unwrap();

        let mut content = Vec::new();
        let mut buffer = [0; 4];

        write.write_all(b"hello").unwrap();
        assert!(!read_pipe(&mut read, &mut content, &mut buffer).unwrap());
        assert_eq!(content, b"hello");

        drop(write);
        assert!(read_pipe(&mut read, &mut content, &mut buffer).unwrap());
        assert_eq!(content, b"hello");
    }
}
