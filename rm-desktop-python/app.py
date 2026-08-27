"""
RmDesktop — приложение удалённого управления рабочим столом.
Python версия с веб-интерфейсом и компиляцией в Windows exe.
"""
import asyncio
import base64
import io
import json
import os
import random
import struct
import sys
import tempfile
import threading
import time
import webbrowser
from http.server import HTTPServer, BaseHTTPRequestHandler
from pathlib import Path

import mss
import websockets
from PIL import Image

from protocol import Message, MessageType, read_message, write_message

# ─── Глобальное состояние ────────────────────────────────────────────
state = {
    "host_running": False,
    "client_connected": False,
    "host_code": "",
    "host_port": 5900,
    "current_frame": b"",
    "frame_size": (0, 0),
    "connected_clients": [],
    "local_ip": "127.0.0.1",
    "ws_clients": set(),
}

# Глобальные объекты
input_handler = None
clipboard_sync = None
capture = None
host_connections = []  # Список (reader, writer) активных соединений


def get_local_ip():
    """Определяет текущий внешний IP адрес через внешний сервис."""
    import urllib.request
    services = [
        "https://api.ipify.org?format=json",
        "https://icanhazip.com",
        "https://httpbin.org/ip",
        "https://ifconfig.me/ip",
    ]
    for url in services:
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "RmDesktop/0.1.0"})
            resp = urllib.request.urlopen(req, timeout=5)
            data = resp.read().decode().strip()
            # Парсим JSON если нужно
            if data.startswith("{"):
                import json
                data = json.loads(data).get("ip", "")
            # Убираем пробелы и переносы
            ip = data.strip()
            if ip and "." in ip:
                print(f"[IP] Внешний IP: {ip}")
                return ip
        except Exception:
            continue
    print("[IP] Не удалось определить внешний IP, используется 127.0.0.1")
    return "127.0.0.1"


def generate_code():
    """Генерирует 6-значный код подключения."""
    chars = "abcdefghijklmnopqrstuvwxyz0123456789"
    return "".join(random.choice(chars) for _ in range(6))


# ─── Захват экрана ──────────────────────────────────────────────────
class ScreenCapture:
    """Поток захвата экрана с JPEG кодированием."""

    def __init__(self, fps=20, quality=60):
        self.fps = fps
        self.quality = quality
        self.running = False
        self.thread = None

    def start(self):
        self.running = True
        self.thread = threading.Thread(target=self._capture_loop, daemon=True)
        self.thread.start()

    def stop(self):
        self.running = False

    def _capture_loop(self):
        interval = 1.0 / self.fps
        with mss.mss() as sct:
            monitor = sct.monitors[1]
            while self.running:
                start = time.time()
                try:
                    screenshot = sct.grab(monitor)
                    img = Image.frombytes("RGB", screenshot.size, screenshot.bgra, "raw", "BGRX")
                    buf = io.BytesIO()
                    img.save(buf, format="JPEG", quality=self.quality, optimize=True)
                    state["current_frame"] = buf.getvalue()
                    state["frame_size"] = (img.width, img.height)
                except Exception as e:
                    print(f"[Захват] Ошибка: {e}")
                elapsed = time.time() - start
                time.sleep(max(0, interval - elapsed))


# ─── Ввод (мышь + клавиатура) ──────────────────────────────────────
class InputHandler:
    """Обработка событий ввода через pynput."""

    def __init__(self):
        self._mouse = None
        self._keyboard = None

    def _get_mouse(self):
        if self._mouse is None:
            from pynput.mouse import Controller
            self._mouse = Controller()
        return self._mouse

    def _get_keyboard(self):
        if self._keyboard is None:
            from pynput.keyboard import Controller
            self._keyboard = Controller()
        return self._keyboard

    def handle_mouse_move(self, data):
        try:
            mouse = self._get_mouse()
            mouse.position = (int(data["x"]), int(data["y"]))
        except Exception:
            pass

    def handle_mouse_click(self, data):
        try:
            from pynput.mouse import Button as MouseButton
            mouse = self._get_mouse()
            mouse.position = (int(data["x"]), int(data["y"]))
            btn = MouseButton.left
            if data.get("button") == "right":
                btn = MouseButton.right
            elif data.get("button") == "middle":
                btn = MouseButton.middle
            if data.get("action") == "press":
                mouse.press(btn)
            else:
                mouse.release(btn)
        except Exception:
            pass

    def handle_key_press(self, data):
        try:
            from pynput.keyboard import Key
            kb = self._get_keyboard()
            chars = data.get("chars")
            if chars:
                kb.type(chars)
                return
            key_name = data.get("key", "")
            key_map = {
                "Enter": Key.enter, "Return": Key.enter,
                "Backspace": Key.backspace, "Tab": Key.tab,
                "Escape": Key.esc, "Delete": Key.delete,
                "ArrowUp": Key.up, "ArrowDown": Key.down,
                "ArrowLeft": Key.left, "ArrowRight": Key.right,
                "Home": Key.home, "End": Key.end,
                "PageUp": Key.page_up, "PageDown": Key.page_down,
                "Space": Key.space,
                "Control": Key.ctrl_l, "Shift": Key.shift_l,
                "Alt": Key.alt_l, "Meta": Key.cmd, "Super": Key.cmd,
                "F1": Key.f1, "F2": Key.f2, "F3": Key.f3, "F4": Key.f4,
                "F5": Key.f5, "F6": Key.f6, "F7": Key.f7, "F8": Key.f8,
                "F9": Key.f9, "F10": Key.f10, "F11": Key.f11, "F12": Key.f12,
            }
            key = key_map.get(key_name)
            if key:
                kb.press(key)
                kb.release(key)
        except Exception:
            pass


# ─── Буфер обмена ──────────────────────────────────────────────────
class ClipboardSync:
    def __init__(self):
        self._last = ""
        self._running = False

    def start(self):
        self._running = True
        threading.Thread(target=self._loop, daemon=True).start()

    def stop(self):
        self._running = False

    def _loop(self):
        import pyperclip
        while self._running:
            try:
                text = pyperclip.paste()
                if text and text != self._last:
                    self._last = text
            except Exception:
                pass
            time.sleep(0.5)

    def set(self, text):
        import pyperclip
        try:
            pyperclip.copy(text)
            self._last = text
        except Exception:
            pass


# ─── WebSocket обработчик ───────────────────────────────────────────
async def ws_handler(websocket):
    state["ws_clients"].add(websocket)
    print(f"[WS] Клиент подключился ({len(state['ws_clients'])} всего)")
    try:
        async for raw in websocket:
            try:
                data = json.loads(raw)
                await handle_ws_message(websocket, data)
            except Exception as e:
                print(f"[WS] Ошибка: {e}")
    except websockets.exceptions.ConnectionClosed:
        pass
    finally:
        state["ws_clients"].discard(websocket)
        print(f"[WS] Клиент отключился ({len(state['ws_clients'])} всего)")


async def handle_ws_message(ws, data):
    """Обработка команд из веб-интерфейса."""
    action = data.get("action")

    if action == "get_status":
        await ws.send(json.dumps({
            "type": "status",
            "host_running": state["host_running"],
            "client_connected": state["client_connected"],
            "local_ip": state["local_ip"],
            "host_port": state["host_port"],
            "host_code": state["host_code"],
        }))

    elif action == "start_host":
        port = data.get("port", 5900)
        code = data.get("code", generate_code())
        state["host_port"] = port
        state["host_code"] = code
        state["local_ip"] = get_local_ip()

        # Запуск TCP сервера в отдельном потоке
        asyncio.get_event_loop().call_soon(
            lambda: asyncio.ensure_future(start_tcp_server(port, code))
        )

        await ws.send(json.dumps({
            "type": "host_started",
            "ip": state["local_ip"],
            "port": port,
            "code": code,
        }))

    elif action == "stop_host":
        state["host_running"] = False
        if capture:
            capture.stop()
        if clipboard_sync:
            clipboard_sync.stop()
        await ws.send(json.dumps({"type": "host_stopped"}))

    elif action == "connect":
        host = data.get("host", "")
        port = data.get("port", 5900)
        code = data.get("code", "")
        asyncio.ensure_future(connect_to_host(host, port, code))
        await ws.send(json.dumps({"type": "connecting"}))

    elif action == "disconnect":
        state["client_connected"] = False
        await ws.send(json.dumps({"type": "disconnected"}))

    elif action == "mouse_move":
        msg = Message.from_data(MessageType.MOUSE_MOVE, {"x": data["x"], "y": data["y"]})
        await broadcast_to_clients(msg)

    elif action == "mouse_click":
        msg = Message.from_data(MessageType.MOUSE_CLICK, {
            "button": data.get("button", "left"),
            "action": data.get("action", "press"),
            "x": data["x"], "y": data["y"],
        })
        await broadcast_to_clients(msg)

    elif action == "key_press":
        msg = Message.from_data(MessageType.KEY_PRESS, {
            "key": data.get("key", ""),
            "chars": data.get("chars"),
        })
        await broadcast_to_clients(msg)

    elif action == "clipboard":
        msg = Message.from_data(MessageType.CLIPBOARD_SYNC, {"text": data.get("text", "")})
        await broadcast_to_clients(msg)


async def broadcast_to_clients(msg):
    """Отправка сообщения всем подключённым клиентам."""
    for writer in list(state["connected_clients"]):
        try:
            await write_message(writer, msg)
        except Exception:
            state["connected_clients"].remove(writer)


# ─── TCP сервер (Хост) ─────────────────────────────────────────────
async def start_tcp_server(port, code):
    """Запуск TCP сервера для хоста."""
    global input_handler, clipboard_sync, capture

    state["host_running"] = True

    # Запуск захвата экрана
    capture = ScreenCapture(fps=20, quality=60)
    capture.start()

    # Синхронизация буфера обмена
    clipboard_sync = ClipboardSync()
    clipboard_sync.start()

    # Инициализация ввода
    input_handler = InputHandler()

    async def client_handler(reader, writer):
        addr = writer.get_extra_info("peername")
        print(f"[Хост] Клиент подключился: {addr}")

        # Чтение handshake
        msg = await read_message(reader)
        if not msg or msg.msg_type != MessageType.HANDSHAKE:
            writer.close()
            return

        data = msg.decode_payload()
        if not data or data.get("code") != code:
            print(f"[Хост] Неверный код от {addr}")
            await write_message(writer, Message(MessageType.DISCONNECT))
            writer.close()
            return

        await write_message(writer, Message(MessageType.HANDSHAKE_ACK))
        state["connected_clients"].append(writer)
        print(f"[Хост] Клиент подтверждён: {addr}")

        # Задача отправки кадров
        async def send_frames():
            while state["host_running"]:
                if state["current_frame"]:
                    msg = Message.from_data(MessageType.SCREEN_FRAME, {
                        "width": state["frame_size"][0],
                        "height": state["frame_size"][1],
                        "jpeg_data": list(state["current_frame"])
                    })
                    try:
                        await write_message(writer, msg)
                    except Exception:
                        break
                await asyncio.sleep(0.05)

        send_task = asyncio.create_task(send_frames())

        try:
            while state["host_running"]:
                msg = await asyncio.wait_for(read_message(reader), timeout=5.0)
                if not msg or msg.msg_type == MessageType.DISCONNECT:
                    break
                data = msg.decode_payload()
                if msg.msg_type == MessageType.MOUSE_MOVE:
                    input_handler.handle_mouse_move(data)
                elif msg.msg_type == MessageType.MOUSE_CLICK:
                    input_handler.handle_mouse_click(data)
                elif msg.msg_type == MessageType.KEY_PRESS:
                    input_handler.handle_key_press(data)
                elif msg.msg_type == MessageType.CLIPBOARD_SYNC:
                    clipboard_sync.set(data.get("text", ""))
        except (asyncio.TimeoutError, ConnectionError):
            pass
        finally:
            send_task.cancel()
            if writer in state["connected_clients"]:
                state["connected_clients"].remove(writer)
            writer.close()
            print(f"[Хост] Клиент отключился: {addr}")

    server = await asyncio.start_server(client_handler, "0.0.0.0", port)
    print(f"[Хост] TCP слушает на {state['local_ip']}:{port}")
    print(f"[Хост] Код: {code}")

    async with server:
        await server.serve_forever()


# ─── Клиент (подключение к хосту) ──────────────────────────────────
async def connect_to_host(host, port, code):
    """Подключение к удалённому хосту."""
    state["client_connected"] = True
    try:
        reader, writer = await asyncio.open_connection(host, port)
    except Exception as e:
        print(f"[Клиент] Ошибка: {e}")
        state["client_connected"] = False
        return

    msg = Message.from_data(MessageType.HANDSHAKE, {"version": 1, "code": code})
    await write_message(writer, msg)

    ack = await read_message(reader)
    if not ack or ack.msg_type != MessageType.HANDSHAKE_ACK:
        print("[Клиент] Отклонено")
        state["client_connected"] = False
        writer.close()
        return

    print("[Клиент] Подключено!")
    try:
        while state["client_connected"]:
            msg = await asyncio.wait_for(read_message(reader), timeout=5.0)
            if not msg or msg.msg_type == MessageType.DISCONNECT:
                break
            data = msg.decode_payload()
            if msg.msg_type == MessageType.SCREEN_FRAME:
                state["current_frame"] = bytes(data["jpeg_data"])
                state["frame_size"] = (data["width"], data["height"])
                # Рассылка кадров через WebSocket
                b64 = base64.b64encode(state["current_frame"]).decode()
                ws_msg = json.dumps({
                    "type": "frame", "data": b64,
                    "width": state["frame_size"][0],
                    "height": state["frame_size"][1],
                })
                for ws in list(state["ws_clients"]):
                    try:
                        await ws.send(ws_msg)
                    except Exception:
                        state["ws_clients"].discard(ws)
    except (asyncio.TimeoutError, ConnectionError):
        pass
    finally:
        state["client_connected"] = False
        writer.close()
        print("[Клиент] Отключено")


# ─── Рассылка кадров (для хоста) ──────────────────────────────────
async def frame_broadcaster():
    """Периодическая отправка кадров через WebSocket (режим хоста)."""
    while True:
        if state["host_running"] and state["current_frame"] and state["ws_clients"]:
            b64 = base64.b64encode(state["current_frame"]).decode()
            ws_msg = json.dumps({
                "type": "frame", "data": b64,
                "width": state["frame_size"][0],
                "height": state["frame_size"][1],
            })
            for ws in list(state["ws_clients"]):
                try:
                    await ws.send(ws_msg)
                except Exception:
                    state["ws_clients"].discard(ws)
        await asyncio.sleep(0.05)


# ─── HTML дашборд ──────────────────────────────────────────────────
DASHBOARD_HTML = r"""<!DOCTYPE html>
<html lang="ru">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>RmDesktop</title>
<style>
*{margin:0;padding:0;box-sizing:border-box}
:root{--bg:#0A0E17;--bg2:#111827;--glass:rgba(17,24,39,0.7);--border:rgba(255,255,255,0.08);--text:#F1F5F9;--text2:#94A3B8;--accent:#06B6D4;--accent2:#22D3EE;--glow:rgba(6,182,212,0.15);--green:#10B981;--red:#EF4444;--purple:#A78BFA}
body{font-family:'Segoe UI',system-ui,sans-serif;background:var(--bg);color:var(--text);height:100vh;overflow:hidden}
body::before{content:'';position:fixed;inset:0;background:radial-gradient(ellipse at 20% 50%,rgba(6,182,212,.06) 0%,transparent 50%),radial-gradient(ellipse at 80% 20%,rgba(139,92,246,.04) 0%,transparent 50%);pointer-events:none}
.app{position:relative;z-index:1;height:100%;display:flex;flex-direction:column;padding:24px 32px;gap:20px}
.header{display:flex;align-items:center;justify-content:space-between}
.logo{display:flex;align-items:center;gap:12px}
.logo-icon{width:40px;height:40px;display:flex;align-items:center;justify-content:center;background:var(--glow);border:1px solid rgba(6,182,212,.3);border-radius:10px;color:var(--accent);font-size:18px}
h1{font-size:20px;font-weight:700;letter-spacing:-.02em}
.ver{font-size:12px;color:#64748B;font-family:monospace}
.panels{display:grid;grid-template-columns:1fr 1fr;gap:20px;flex:1;min-height:0}
.panel{background:var(--glass);backdrop-filter:blur(20px);border:1px solid var(--border);border-radius:14px;padding:24px;display:flex;flex-direction:column;gap:16px;transition:border-color .2s}
.panel:hover{border-color:rgba(255,255,255,.15)}
.ph{display:flex;align-items:center;gap:14px}
.pi{width:44px;height:44px;display:flex;align-items:center;justify-content:center;border-radius:10px;font-size:18px}
.pi.h{background:var(--glow);border:1px solid rgba(6,182,212,.2);color:var(--accent)}
.pi.c{background:rgba(139,92,246,.12);border:1px solid rgba(139,92,246,.2);color:var(--purple)}
.ph h2{font-size:16px;font-weight:600}
.sub{font-size:13px;color:var(--text2);margin-top:2px}
.st{display:flex;align-items:center;gap:8px}
.dot{width:8px;height:8px;border-radius:50%;background:#64748B}
.dot.on{background:var(--green);box-shadow:0 0 8px rgba(16,185,129,.3);animation:p 2s infinite}
@keyframes p{0%,100%{opacity:1}50%{opacity:.5}}
.ipb{background:rgba(6,182,212,.06);border:1px solid rgba(6,182,212,.15);border-radius:10px;padding:14px 16px;display:flex;align-items:center;justify-content:space-between}
.ipv{font-family:monospace;font-size:18px;font-weight:600;color:var(--accent);letter-spacing:.02em}
.cb{background:none;border:none;color:var(--text2);cursor:pointer;padding:6px;border-radius:6px;font-size:14px}
.cb:hover{background:rgba(255,255,255,.05);color:var(--text)}
.cr{display:flex;align-items:center;justify-content:space-between;padding:10px 14px;background:rgba(255,255,255,.03);border:1px solid var(--border);border-radius:6px;margin-top:8px}
.cl{font-size:12px;color:#64748B;text-transform:uppercase;letter-spacing:.05em}
.cv{font-family:monospace;font-size:16px;font-weight:600;letter-spacing:.15em}
.fg{display:flex;flex-direction:column;gap:6px}
.fg label{font-size:12px;color:#64748B;text-transform:uppercase;letter-spacing:.05em;font-weight:500}
.fg input{background:rgba(255,255,255,.04);border:1px solid var(--border);border-radius:6px;padding:10px 12px;color:var(--text);font-size:14px;font-family:inherit;outline:none;transition:border-color .2s}
.fg input:focus{border-color:var(--accent);box-shadow:0 0 0 2px var(--glow)}
.fr{display:grid;grid-template-columns:1fr 1fr;gap:12px}
.btn{display:flex;align-items:center;justify-content:center;gap:8px;padding:12px 20px;border:none;border-radius:10px;font-size:14px;font-weight:600;font-family:inherit;cursor:pointer;transition:all .2s;width:100%}
.btn:disabled{opacity:.5;cursor:not-allowed}
.ba{background:var(--accent);color:var(--bg)}
.ba:hover:not(:disabled){background:var(--accent2);box-shadow:0 0 20px var(--glow)}
.bp{background:rgba(139,92,246,.15);color:var(--purple);border:1px solid rgba(139,92,246,.3)}
.bp:hover:not(:disabled){background:rgba(139,92,246,.25)}
.br{background:rgba(239,68,68,.12);color:var(--red);border:1px solid rgba(239,68,68,.25)}
.br:hover:not(:disabled){background:rgba(239,68,68,.2)}
#rv{display:none;position:fixed;inset:0;background:#000;z-index:100}
#rv.on{display:block}
#rc{width:100%;height:100%;object-fit:contain;cursor:crosshair}
.tb{position:absolute;top:0;left:0;right:0;height:44px;background:rgba(10,14,23,.85);backdrop-filter:blur(12px);border-bottom:1px solid var(--border);display:flex;align-items:center;justify-content:space-between;padding:0 16px;z-index:101}
.tl{display:flex;align-items:center;gap:16px;font-size:13px}
.tr{display:flex;align-items:center;gap:8px}
.tbn{background:none;border:none;color:var(--text2);cursor:pointer;padding:6px;border-radius:6px;font-size:14px}
.tbn:hover{background:rgba(255,255,255,.08);color:var(--text)}
</style>
</head>
<body>
<div class="app">
  <div class="header">
    <div class="logo">
      <div class="logo-icon">&#128421;</div>
      <div><h1>RmDesktop</h1></div>
    </div>
    <span class="ver">v0.1.0 Python</span>
  </div>
  <div class="panels">
    <div class="panel">
      <div class="ph">
        <div class="pi h">&#128225;</div>
        <div><h2>Host</h2><p class="sub">Share your screen</p></div>
      </div>
      <div class="st"><div class="dot" id="hd"></div><span id="ht">Ready</span></div>
      <div id="hip" style="display:none">
        <div class="ipb">
          <span class="ipv" id="hipv"></span>
          <button class="cb" onclick="copyIp()">&#128203;</button>
        </div>
        <div class="cr">
          <span class="cl">Code</span>
          <span class="cv" id="hcv"></span>
        </div>
      </div>
      <div class="fg"><label>Port</label><input type="number" id="hp" value="5900"></div>
      <button class="btn ba" id="hb" onclick="toggleHost()">&#9654; Start Host</button>
    </div>
    <div class="panel">
      <div class="ph">
        <div class="pi c">&#128279;</div>
        <div><h2>Connect</h2><p class="sub">Control remote machine</p></div>
      </div>
      <div class="fg"><label>Host IP</label><input type="text" id="ch" placeholder="203.0.113.42"></div>
      <div class="fr">
        <div class="fg"><label>Port</label><input type="number" id="cp" value="5900"></div>
        <div class="fg"><label>Code</label><input type="text" id="cc" placeholder="6 chars" maxlength="6"></div>
      </div>
      <button class="btn bp" id="cbn" onclick="connectRemote()">&#128279; Connect</button>
    </div>
  </div>
</div>
<div id="rv">
  <div class="tb">
    <div class="tl"><span>&#9679; Connected</span><span id="fps">0 fps</span></div>
    <div class="tr">
      <button class="tbn" onclick="sendClip()">&#128203;</button>
      <button class="tbn" onclick="disconnect()">&#10006;</button>
    </div>
  </div>
  <canvas id="rc"></canvas>
</div>
<script>
let ws,canvas,ctx,active=false,fc=0,lf=Date.now();
function init(){
  canvas=document.getElementById('rc');
  ctx=canvas.getContext('2d');
  ws=new WebSocket('ws://'+location.hostname+':8081/ws');
  ws.onopen=()=>ws.send(JSON.stringify({action:'get_status'}));
  ws.onmessage=e=>{const d=JSON.parse(e.data);handleMsg(d)};
  document.addEventListener('keydown',e=>{if(active){e.preventDefault();sendKey(e)}});
  canvas.addEventListener('mousemove',e=>{if(active)sendMouse(e,'move')});
  canvas.addEventListener('mousedown',e=>{if(active){e.preventDefault();sendMouse(e,'press')}});
  canvas.addEventListener('mouseup',e=>{if(active)sendMouse(e,'release')});
  canvas.addEventListener('contextmenu',e=>e.preventDefault());
  requestAnimationFrame(loop);
}
function handleMsg(d){
  if(d.type==='status'){if(d.host_running)setHostUI(d.ip+':'+d.port,d.code)}
  else if(d.type==='host_started')setHostUI(d.ip+':'+d.port,d.code);
  else if(d.type==='host_stopped')resetHostUI();
  else if(d.type==='frame')drawFrame(d);
  else if(d.type==='connecting')document.getElementById('cbn').textContent='Connecting...';
}
function setHostUI(addr,code){
  document.getElementById('hd').className='dot on';
  document.getElementById('ht').textContent='Listening';
  document.getElementById('hip').style.display='block';
  document.getElementById('hipv').textContent=addr;
  document.getElementById('hcv').textContent=code;
  document.getElementById('hb').className='btn br';
  document.getElementById('hb').innerHTML='&#9632; Stop';
}
function resetHostUI(){
  document.getElementById('hd').className='dot';
  document.getElementById('ht').textContent='Ready';
  document.getElementById('hip').style.display='none';
  document.getElementById('hb').className='btn ba';
  document.getElementById('hb').innerHTML='&#9654; Start Host';
}
function toggleHost(){
  const code=Array.from({length:6},()=>'abcdefghijklmnopqrstuvwxyz0123456789'[~~(Math.random()*36)]).join('');
  ws.send(JSON.stringify({action:'start_host',port:parseInt(document.getElementById('hp').value)||5900,code}));
}
function copyIp(){navigator.clipboard.writeText(document.getElementById('hipv').textContent)}
function connectRemote(){
  ws.send(JSON.stringify({action:'connect',host:document.getElementById('ch').value,port:parseInt(document.getElementById('cp').value)||5900,code:document.getElementById('cc').value}));
  setTimeout(()=>{active=true;document.getElementById('rv').className='on';document.getElementById('cbn').innerHTML='&#128279; Connect'},1500);
}
function disconnect(){active=false;document.getElementById('rv').className='';ws.send(JSON.stringify({action:'disconnect'}))}
function drawFrame(d){
  const img=new Image();
  img.onload=()=>{canvas.width=img.width;canvas.height=img.height;ctx.drawImage(img,0,0);fc++;const n=Date.now();if(n-lf>=1000){document.getElementById('fps').textContent=fc+' fps';fc=0;lf=n}};
  img.src='data:image/jpeg;base64,'+d.data;
}
function loop(){requestAnimationFrame(loop)}
function gc(e){const r=canvas.getBoundingClientRect();return{x:(e.clientX-r.left)*(canvas.width/r.width),y:(e.clientY-r.top)*(canvas.height/r.height)}}
function sendMouse(e,t){
  const p=gc(e);
  if(t==='move')ws.send(JSON.stringify({action:'mouse_move',x:p.x,y:p.y}));
  else ws.send(JSON.stringify({action:'mouse_click',button:e.button===2?'right':'left',action:t==='press'?'press':'release',x:p.x,y:p.y}));
}
function sendKey(e){
  const k=e.key;
  ws.send(JSON.stringify({action:'key_press',key:k(chars:k.length===1?k:null)}));
}
function sendClip(){navigator.clipboard.readText().then(t=>ws.send(JSON.stringify({action:'clipboard',text:t})))}
window.onload=init;
</script>
</body>
</html>"""


# ─── HTTP обработчик ───────────────────────────────────────────────
class DashboardHandler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/" or self.path == "/index.html":
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.end_headers()
            self.wfile.write(DASHBOARD_HTML.encode("utf-8"))
        else:
            self.send_response(404)
            self.end_headers()

    def log_message(self, format, *args):
        pass


# ─── Запуск ────────────────────────────────────────────────────────
def start_http_server(port):
    """Запуск HTTP сервера в отдельном потоке."""
    server = HTTPServer(("0.0.0.0", port), DashboardHandler)
    print(f"[Веб] Дашборд: http://localhost:{port}")
    server.serve_forever()


def main():
    """Главная функция запуска (синхронная обёртка)."""
    state["local_ip"] = get_local_ip()

    print("=" * 50)
    print("  RmDesktop — Remote Desktop Control")
    print("  Python version")
    print("=" * 50)

    # Запуск HTTP в фоне
    http_thread = threading.Thread(target=start_http_server, args=(8080,), daemon=True)
    http_thread.start()

    # Запуск WebSocket + asyncio
    async def run_ws():
        ws_server = await websockets.serve(ws_handler, "0.0.0.0", 8081)
        print(f"[Веб] WebSocket: ws://localhost:8081")
        asyncio.create_task(frame_broadcaster())
        print("[Готово] Откройте http://localhost:8080")
        await asyncio.Future()

    try:
        asyncio.run(run_ws())
    except KeyboardInterrupt:
        print("\n[Выход]")
        state["host_running"] = False


if __name__ == "__main__":
    main()
