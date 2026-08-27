"""
Протокол обмена сообщениями для RmDesktop.
Бинарный формат: 4 байта длина + 1 байт тип + payload (JSON).
"""
import struct
import json
from enum import IntEnum
from typing import Optional


class MessageType(IntEnum):
    HANDSHAKE = 0x01
    HANDSHAKE_ACK = 0x02
    SCREEN_FRAME = 0x03
    MOUSE_MOVE = 0x04
    MOUSE_CLICK = 0x05
    KEY_PRESS = 0x06
    CLIPBOARD_SYNC = 0x07
    FILE_START = 0x08
    FILE_CHUNK = 0x09
    FILE_END = 0x0A
    DISCONNECT = 0xFF


class Message:
    def __init__(self, msg_type: MessageType, payload: bytes = b""):
        self.msg_type = msg_type
        self.payload = payload

    @classmethod
    def from_data(cls, msg_type: MessageType, data: dict) -> "Message":
        payload = json.dumps(data).encode("utf-8")
        return cls(msg_type, payload)

    def serialize(self) -> bytes:
        length = len(self.payload)
        return struct.pack(">I", length) + bytes([self.msg_type]) + self.payload

    def decode_payload(self) -> Optional[dict]:
        if not self.payload:
            return None
        try:
            return json.loads(self.payload.decode("utf-8"))
        except Exception:
            return None


async def read_message(reader) -> Optional[Message]:
    """Читает сообщение из StreamReader."""
    try:
        header = await reader.readexactly(4)
        length = struct.unpack(">I", header)[0]

        if length > 50 * 1024 * 1024:
            return None

        type_byte = await reader.readexactly(1)
        msg_type = MessageType(type_byte[0])

        payload = b""
        if length > 0:
            payload = await reader.readexactly(length)

        return Message(msg_type, payload)
    except Exception:
        return None


async def write_message(writer, msg: Message):
    """Записывает сообщение в StreamWriter."""
    writer.write(msg.serialize())
    await writer.drain()
