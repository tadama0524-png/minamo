// アプリ本体：ウィンドウ、タブ、Servoからの通知
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use euclid::{Point2D, Rect, Scale, Size2D};
use servo::*;
use url::Url;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{Window, WindowId};

use crate::{adblock::AdBlock, config::Config, ui::toolbar};

#[derive(Clone)]
struct Waker(EventLoopProxy<()>);
impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> { Box::new(self.clone()) }
    fn wake(&self) { let _ = self.0.send_event(()); }
}

struct State {
    window: Window,
    servo: Servo,
    config: Config,
    adblock: AdBlock,
    // 画面全体と、その中の2つの描画先（ツールバー用・ページ用）
    screen: Rc<WindowRenderingContext>,
    bar_area: Rc<OffscreenRenderingContext>,
    page_area: Rc<OffscreenRenderingContext>,
    bar: RefCell<Option<WebView>>,
    tabs: RefCell<Vec<WebView>>,
    active: Cell<usize>,
    blocked: Cell<u32>,
    cursor: Cell<(f32, f32)>,
    typing_in_bar: Cell<bool>,
}

// ウィンドウの大きさを (ツールバー, ページ) に分ける
fn split(size: PhysicalSize<u32>, scale: f64) -> (PhysicalSize<u32>, PhysicalSize<u32>) {
    let w = size.width.max(1);
    let bar = (toolbar::HEIGHT as f64 * scale) as u32;
    let page = size.height.saturating_sub(bar).max(1);
    (PhysicalSize::new(w, bar.max(1)), PhysicalSize::new(w, page))
}

impl State {
    fn current(&self) -> Option<WebView> {
        self.tabs.borrow().get(self.active.get()).cloned()
    }

    fn is_bar(&self, v: &WebView) -> bool {
        self.bar.borrow().as_ref().map(|b| b.id()) == Some(v.id())
    }

    fn open(self: &Rc<Self>, url: &str) {
        let Ok(url) = Url::parse(url) else { return };
        let view = WebViewBuilder::new(&self.servo, self.page_area.clone())
            .url(url)
            .hidpi_scale_factor(Scale::new(self.window.scale_factor() as f32))
            .delegate(self.clone())
            .build();
        self.tabs.borrow_mut().push(view);
        self.select(self.tabs.borrow().len() - 1);
    }

    fn select(&self, i: usize) {
        for (n, view) in self.tabs.borrow().iter().enumerate() {
            if n == i { view.show() } else { view.hide() }
        }
        self.active.set(i);
        self.refresh();
    }

    // いまの状態をツールバーに伝えて描き直す
    fn refresh(&self) {
        let titles: Vec<String> = self.tabs.borrow().iter()
            .map(|v| v.page_title().filter(|t| !t.is_empty()).unwrap_or("新しいタブ".into()))
            .collect();
        let title = titles.get(self.active.get()).cloned().unwrap_or_default();
        self.window.set_title(&format!("{title} - Minamo"));
        let url = self.current().and_then(|v| v.url()).map(String::from).unwrap_or_default();
        let data = serde_json::json!({
            "tabs": titles, "active": self.active.get(),
            "url": url, "blocked": self.blocked.get()
        });
        if let Some(bar) = self.bar.borrow().as_ref() {
            bar.evaluate_javascript(format!("render({data})"), |_| {});
        }
        self.window.request_redraw();
    }

    // ツールバーから届いた命令を実行する
    fn command(self: &Rc<Self>, url: &Url) {
        let arg = |name: &str| url.query_pairs().find(|p| p.0 == name).map(|p| p.1.into_owned());
        let index = arg("i").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        let current = self.current();
        match url.host_str().unwrap_or("") {
            "back" => { current.map(|v| v.go_back(1)); }
            "forward" => { current.map(|v| v.go_forward(1)); }
            "reload" => { current.map(|v| v.reload()); }
            "home" => self.go(&self.config.home),
            "go" => self.go(&arg("u").unwrap_or_default()),
            "new" => self.open(&self.config.home),
            "select" => self.select(index),
            "close" => {
                // 最後の1枚は閉じない
                let count = self.tabs.borrow().len();
                if count > 1 && index < count {
                    self.tabs.borrow_mut().remove(index);
                    let a = self.active.get();
                    let next = if index < a { a - 1 } else { a.min(count - 2) };
                    self.select(next);
                }
            }
            _ => {}
        }
    }

    // 入力がURLならそのまま、違えば検索する
    fn go(&self, input: &str) {
        let input = input.trim();
        let text = if input.starts_with("http://") || input.starts_with("https://") {
            input.to_string()
        } else if input.contains('.') && !input.contains(' ') {
            format!("https://{input}")
        } else {
            let q: String = url::form_urlencoded::byte_serialize(input.as_bytes()).collect();
            format!("{}{q}", self.config.search)
        };
        if let (Ok(url), Some(view)) = (Url::parse(&text), self.current()) {
            view.load(url);
        }
    }

    fn draw(&self) {
        let (bar_size, page_size) = split(self.window.inner_size(), self.window.scale_factor());
        if let Some(v) = self.bar.borrow().as_ref() { v.paint(); }
        if let Some(v) = self.current() { v.paint(); }
        let _ = self.screen.make_current();
        self.screen.prepare_for_rendering();
        let gl = self.screen.glow_gl_api();
        // OpenGLは左下が原点なので、ページが下、ツールバーが上
        let areas = [(&self.page_area, 0, page_size), (&self.bar_area, page_size.height, bar_size)];
        for (area, y, size) in areas {
            if let Some(copy) = area.render_to_parent_callback() {
                let rect = Rect::new(
                    Point2D::new(0, y as i32),
                    Size2D::new(size.width as i32, size.height as i32),
                );
                copy(&gl, rect);
            }
        }
        self.screen.present();
    }

    // マウスの下にある画面と、その中での座標を返す
    fn under_cursor(&self) -> (Option<WebView>, WebViewPoint) {
        let (x, y) = self.cursor.get();
        let h = toolbar::HEIGHT * self.window.scale_factor() as f32;
        let (view, y) = if y < h {
            (self.bar.borrow().clone(), y)
        } else {
            (self.current(), y - h)
        };
        (view, servo::DevicePoint::new(x, y).into())
    }
}

// ページ（タブ）からの通知
impl WebViewDelegate for State {
    fn notify_new_frame_ready(&self, _: WebView) { self.window.request_redraw(); }
    fn notify_page_title_changed(&self, v: WebView, _: Option<String>) {
        if !self.is_bar(&v) { self.refresh(); }
    }
    fn notify_url_changed(&self, v: WebView, _: Url) {
        if !self.is_bar(&v) { self.refresh(); }
    }
    fn notify_load_status_changed(&self, v: WebView, s: LoadStatus) {
        if self.is_bar(&v) && s == LoadStatus::Complete { self.refresh(); }
    }
    fn load_web_resource(&self, _: WebView, load: WebResourceLoad) {
        let url = load.request.url.clone();
        if self.adblock.is_blocked(&url) {
            load.intercept(WebResourceResponse::new(url)).cancel();
            self.blocked.set(self.blocked.get() + 1);
            self.refresh();
        }
    }
}

enum App {
    Starting(Option<Config>, Waker, Pending),
    Running(Rc<State>, Pending),
}
// ツールバーの命令は一旦ためて、Servoの処理後に実行する
type Pending = Rc<RefCell<Vec<Url>>>;

struct BarDelegate(Rc<State>, Pending);
impl WebViewDelegate for BarDelegate {
    fn notify_new_frame_ready(&self, v: WebView) { self.0.notify_new_frame_ready(v); }
    fn notify_load_status_changed(&self, v: WebView, s: LoadStatus) {
        self.0.notify_load_status_changed(v, s);
    }
    // minamo:// を受け付けるのはツールバーだけ（Webページからは操作できない）
    fn request_navigation(&self, _: WebView, request: NavigationRequest) {
        if request.url.scheme() == "minamo" {
            self.1.borrow_mut().push(request.url.clone());
            request.deny();
        } else {
            request.allow();
        }
    }
}

fn start(el: &ActiveEventLoop, config: Config, waker: Waker, pending: Pending) -> anyhow::Result<Rc<State>> {
    let window = el.create_window(Window::default_attributes().with_title("Minamo"))?;
    let screen = WindowRenderingContext::new(el.display_handle()?, window.window_handle()?, window.inner_size())
        .map_err(|e| anyhow::anyhow!("描画の初期化に失敗: {e:?}"))?;
    let screen = Rc::new(screen);
    let _ = screen.make_current();
    let (bar_size, page_size) = split(window.inner_size(), window.scale_factor());
    let servo = ServoBuilder::default().event_loop_waker(Box::new(waker)).build();
    servo.setup_logging();
    let state = Rc::new(State {
        bar_area: Rc::new(screen.offscreen_context(bar_size)),
        page_area: Rc::new(screen.offscreen_context(page_size)),
        screen, window, servo, config,
        adblock: AdBlock::load(),
        bar: Default::default(), tabs: Default::default(),
        active: Cell::new(0), blocked: Cell::new(0),
        cursor: Cell::new((0.0, 0.0)), typing_in_bar: Cell::new(false),
    });
    let bar = WebViewBuilder::new(&state.servo, state.bar_area.clone())
        .url(toolbar::page(&state.config.theme)?)
        .hidpi_scale_factor(Scale::new(state.window.scale_factor() as f32))
        .delegate(Rc::new(BarDelegate(state.clone(), pending)))
        .build();
    *state.bar.borrow_mut() = Some(bar);
    state.open(&state.config.home);
    Ok(state)
}

impl App {
    // Servoの処理を進め、たまった命令を実行する
    fn pump(&self) {
        if let App::Running(state, pending) = self {
            state.servo.spin_event_loop();
            let commands: Vec<Url> = pending.borrow_mut().drain(..).collect();
            for url in commands { state.command(&url); }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if let App::Starting(config, waker, pending) = self {
            let Some(config) = config.take() else { return };
            let pending = pending.clone();
            match start(el, config, waker.clone(), pending.clone()) {
                Ok(state) => *self = App::Running(state, pending),
                Err(e) => { eprintln!("起動に失敗: {e}"); el.exit(); }
            }
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) { self.pump(); }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        self.pump();
        let App::Running(s, _) = self else { return };
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => s.draw(),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                s.screen.resize(size);
                let (bar, page) = split(size, s.window.scale_factor());
                if let Some(v) = s.bar.borrow().as_ref() { v.resize(bar); }
                for v in s.tabs.borrow().iter() { v.resize(page); }
            }
            WindowEvent::CursorMoved { position, .. } => {
                s.cursor.set((position.x as f32, position.y as f32));
                if let (Some(v), point) = s.under_cursor() {
                    v.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(point)));
                }
            }
            WindowEvent::MouseInput { state, button: winit::event::MouseButton::Left, .. } => {
                let action = if state == ElementState::Pressed { MouseButtonAction::Down } else { MouseButtonAction::Up };
                s.typing_in_bar.set(s.cursor.get().1 < toolbar::HEIGHT * s.window.scale_factor() as f32);
                if let (Some(v), point) = s.under_cursor() {
                    v.notify_input_event(InputEvent::MouseButton(MouseButtonEvent::new(action, MouseButton::Left, point)));
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (x, y, mode) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x as f64 * 76.0, y as f64 * 76.0, WheelMode::DeltaLine),
                    MouseScrollDelta::PixelDelta(p) => (p.x, p.y, WheelMode::DeltaPixel),
                };
                if let (Some(v), point) = s.under_cursor() {
                    let wheel = WheelEvent::new(WheelDelta { x, y, z: 0.0, mode }, point, Modifiers::default());
                    v.notify_input_event(InputEvent::Wheel(wheel));
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let view = if s.typing_in_bar.get() { s.bar.borrow().clone() } else { s.current() };
                let state = if event.state == ElementState::Pressed { KeyState::Down } else { KeyState::Up };
                if let (Some(v), Some(key)) = (view, crate::input::key(&event.logical_key)) {
                    v.notify_input_event(InputEvent::Keyboard(KeyboardEvent::from_state_and_key(state, key)));
                }
            }
            _ => {}
        }
    }
}

pub fn run(config: Config) -> anyhow::Result<()> {
    let event_loop = EventLoop::new()?;
    let waker = Waker(event_loop.create_proxy());
    let mut app = App::Starting(Some(config), waker, Default::default());
    Ok(event_loop.run_app(&mut app)?)
}
