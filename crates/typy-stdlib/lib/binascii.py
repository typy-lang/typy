"""Conversion between binary data and ASCII"""

# The results and messages are CPython 3.15's (ADR-0029), with the parameters Python 3.12
# has; the uuencode and quoted-printable codecs and `crc_hqx` follow CPython's
# `Modules/binascii.c` step by step (LIB-31).


class Error(ValueError):
    pass


class Incomplete(Exception):
    pass


_BASE64 = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
_HEX = b"0123456789abcdef"


def _ascii(data: str | bytes) -> bytes:
    """Returns the bytes of `data`, which a `str` gives only of ASCII characters."""
    if isinstance(data, str):
        if not data.isascii():
            raise ValueError("string argument should contain only ASCII characters")
        return data.encode("ascii")
    return data


def _base64_values() -> list[int]:
    values = [64] * 256
    for index, character in enumerate(_BASE64):
        values[character] = index
    return values


_BASE64_VALUES = _base64_values()


def b2a_base64(data: bytes, /, *, newline: bool = True) -> bytes:
    """Base64-code line of data."""
    encoded = bytearray()
    full = len(data) - len(data) % 3
    for index in range(0, full, 3):
        chunk = (data[index] << 16) | (data[index + 1] << 8) | data[index + 2]
        encoded.append(_BASE64[chunk >> 18])
        encoded.append(_BASE64[(chunk >> 12) & 63])
        encoded.append(_BASE64[(chunk >> 6) & 63])
        encoded.append(_BASE64[chunk & 63])
    left = len(data) - full
    if left == 1:
        chunk = data[full] << 16
        encoded.append(_BASE64[chunk >> 18])
        encoded.append(_BASE64[(chunk >> 12) & 63])
        encoded.extend(b"==")
    elif left == 2:
        chunk = (data[full] << 16) | (data[full + 1] << 8)
        encoded.append(_BASE64[chunk >> 18])
        encoded.append(_BASE64[(chunk >> 12) & 63])
        encoded.append(_BASE64[(chunk >> 6) & 63])
        encoded.extend(b"=")
    if newline:
        encoded.extend(b"\n")
    return bytes(encoded)


def a2b_base64(data: str | bytes, /, *, strict_mode: bool = False) -> bytes:
    """Decode a line of base64 data.

      strict_mode
        When set to true, bytes that are not part of the base64 standard are
        not allowed.  The same applies to excess data after padding (= / ==).
    """
    return _base64_decoded(_ascii(data), strict_mode, True)


def _base64_decoded(text: bytes, strict_mode: bool, padded: bool) -> bytes:
    """Returns the bytes base64 `text` encodes, as CPython 3.15 decodes it. Without
    `padded`, padding is optional and `=` is a character outside the alphabet."""
    decoded = bytearray()
    quad_pos = 0
    leftchar = 0
    pads = 0
    for character in text:
        if padded and character == 61:
            pads += 1
            # RFC 4648, section 3.3: padding inside the data, and excess padding, may be
            # skipped.
            if (quad_pos >= 2 and quad_pos + pads <= 4) or not strict_mode:
                continue
            if quad_pos == 1:
                break
            if quad_pos == 0 and len(decoded) == 0:
                raise Error("Leading padding not allowed")
            raise Error("Excess padding not allowed")
        value = _BASE64_VALUES[character]
        if value >= 64:
            if strict_mode:
                raise Error("Padding not allowed" if character == 61 else "Only base64 data is allowed")
            continue
        if pads != 0 and strict_mode:
            if quad_pos + pads == 4:
                raise Error("Excess data after padding")
            raise Error("Discontinuous padding not allowed")
        pads = 0
        if quad_pos == 0:
            quad_pos = 1
            leftchar = value
        elif quad_pos == 1:
            quad_pos = 2
            decoded.append(((leftchar << 2) | (value >> 4)) & 255)
            leftchar = value & 15
        elif quad_pos == 2:
            quad_pos = 3
            decoded.append(((leftchar << 4) | (value >> 2)) & 255)
            leftchar = value & 3
        else:
            quad_pos = 0
            decoded.append(((leftchar << 6) | value) & 255)
            leftchar = 0
    if quad_pos == 1:
        raise Error(
            "Invalid base64-encoded string: number of data characters (%d) cannot be 1 more "
            "than a multiple of 4" % (len(decoded) // 3 * 4 + 1)
        )
    if padded and quad_pos != 0 and quad_pos + pads < 4:
        raise Error("Incorrect padding")
    return bytes(decoded)


def hexlify(data: bytes, sep: str | bytes | None = None, bytes_per_sep: int = 1) -> bytes:
    """Hexadecimal representation of binary data."""
    digits = bytearray()
    for byte in data:
        digits.append(_HEX[byte >> 4])
        digits.append(_HEX[byte & 15])
    if sep is None or bytes_per_sep == 0 or len(data) == 0:
        return bytes(digits)
    separator = _ascii(sep)
    if len(separator) != 1:
        raise ValueError("sep must be length 1.")
    group = abs(bytes_per_sep) * 2
    pieces: list[bytes] = []
    if bytes_per_sep > 0:
        first = len(digits) % group or group
        pieces.append(bytes(digits[:first]))
        for start in range(first, len(digits), group):
            pieces.append(bytes(digits[start : start + group]))
    else:
        for start in range(0, len(digits), group):
            pieces.append(bytes(digits[start : start + group]))
    return separator.join(pieces)


def b2a_hex(data: bytes, sep: str | bytes | None = None, bytes_per_sep: int = 1) -> bytes:
    """Hexadecimal representation of binary data."""
    return hexlify(data, sep, bytes_per_sep)


def _hex_value(character: int) -> int:
    """Returns the value of a hexadecimal digit, or 16 for any other character."""
    if 48 <= character <= 57:
        return character - 48
    if 97 <= character <= 102:
        return character - 87
    if 65 <= character <= 70:
        return character - 55
    return 16


def unhexlify(hexstr: str | bytes, /) -> bytes:
    """Binary data of hexadecimal representation."""
    decoded = bytearray()
    high = -1
    for character in _ascii(hexstr):
        value = _hex_value(character)
        if value >= 16:
            raise Error("Non-hexadecimal digit found")
        if high < 0:
            high = value
        else:
            decoded.append((high << 4) | value)
            high = -1
    if high >= 0:
        raise Error("Odd number of hexadecimal digits")
    return bytes(decoded)


def a2b_hex(hexstr: str | bytes, /) -> bytes:
    """Binary data of hexadecimal representation."""
    return unhexlify(hexstr)


def _crc_table() -> list[int]:
    table: list[int] = []
    for index in range(256):
        value = index
        for _bit in range(8):
            if value & 1:
                value = (value >> 1) ^ 0xEDB88320
            else:
                value >>= 1
        table.append(value)
    return table


_CRC_TABLE = _crc_table()


def crc32(data: bytes, crc: int = 0, /) -> int:
    """Compute CRC-32 incrementally."""
    value = ~crc & 0xFFFFFFFF
    for byte in data:
        value = _CRC_TABLE[(value ^ byte) & 255] ^ (value >> 8)
    return ~value & 0xFFFFFFFF


def a2b_uu(data: str | bytes, /) -> bytes:
    """Decode a line of uuencoded data."""
    ascii_data = _ascii(data)
    if len(ascii_data) == 0:
        raise Error("Missing length byte")
    bin_len = (ascii_data[0] - 32) & 0o77
    decoded = bytearray()
    leftchar = 0
    leftbits = 0
    position = 1
    remaining = len(ascii_data) - 1
    while bin_len > 0:
        character = ascii_data[position] if remaining > 0 else 0
        # A line end, or the end of the data, reads as spaces some encoders leave out.
        if character == 10 or character == 13 or remaining <= 0:
            character = 0
        else:
            # `` ` `` stands for zero as well as a space does.
            if character < 32 or character > 96:
                raise Error("Illegal char")
            character = (character - 32) & 0o77
        leftchar = (leftchar << 6) | character
        leftbits += 6
        if leftbits >= 8:
            leftbits -= 8
            decoded.append((leftchar >> leftbits) & 0xFF)
            leftchar &= (1 << leftbits) - 1
            bin_len -= 1
        remaining -= 1
        position += 1
    while remaining > 0:
        if ascii_data[position] not in (32, 96, 10, 13):
            raise Error("Trailing garbage")
        position += 1
        remaining -= 1
    return bytes(decoded)


def b2a_uu(data: bytes, /, *, backtick: bool = False) -> bytes:
    """Uuencode line of data."""
    bin_len = len(data)
    if bin_len > 45:
        raise Error("At most 45 bytes at once")
    encoded = bytearray()
    encoded.append(96 if backtick and bin_len == 0 else 32 + bin_len)
    leftchar = 0
    leftbits = 0
    position = 0
    while bin_len > 0 or leftbits != 0:
        # The last group is padded with zero bits; the accumulator wraps as C's does.
        byte = data[position] if bin_len > 0 else 0
        leftchar = ((leftchar << 8) | byte) & 0xFFFFFFFF
        leftbits += 8
        while leftbits >= 6:
            group = (leftchar >> (leftbits - 6)) & 0x3F
            leftbits -= 6
            encoded.append(96 if backtick and group == 0 else group + 32)
        bin_len -= 1
        position += 1
    encoded.append(10)
    return bytes(encoded)


def a2b_qp(data: str | bytes, header: bool = False) -> bytes:
    """Decode a string of qp-encoded data."""
    ascii_data = _ascii(data)
    length = len(ascii_data)
    decoded = bytearray()
    position = 0
    while position < length:
        character = ascii_data[position]
        if character == 61:
            position += 1
            if position >= length:
                break
            following = ascii_data[position]
            if following == 10 or following == 13:
                # A soft line break ends at the next line feed.
                if following != 10:
                    while position < length and ascii_data[position] != 10:
                        position += 1
                if position < length:
                    position += 1
            elif following == 61:
                decoded.append(61)
                position += 1
            elif (
                position + 1 < length
                and _hex_value(following) < 16
                and _hex_value(ascii_data[position + 1]) < 16
            ):
                decoded.append(_hex_value(following) << 4 | _hex_value(ascii_data[position + 1]))
                position += 2
            else:
                decoded.append(61)
        elif header and character == 95:
            decoded.append(32)
            position += 1
        else:
            decoded.append(character)
            position += 1
    return bytes(decoded)


_MAXLINESIZE = 76
_UPPER_HEX = b"0123456789ABCDEF"


def _quoted(encoded: bytearray, byte: int) -> None:
    """Appends the two upper-case hexadecimal digits of `byte`."""
    encoded.append(_UPPER_HEX[byte >> 4])
    encoded.append(_UPPER_HEX[byte & 15])


def _soft_break(encoded: bytearray, crlf: bool) -> None:
    """Appends a soft line break, `=` and the line end the data uses."""
    encoded.append(61)
    if crlf:
        encoded.append(13)
    encoded.append(10)


def _qp_quotes(data: bytes, position: int, line_length: int, flags: tuple[bool, bool, bool]) -> bool:
    """Returns whether the byte at `position` is written as `=XX`, as CPython's `b2a_qp`
    decides it."""
    quotetabs, istext, header = flags
    byte = data[position]
    last = position + 1 == len(data)
    following = -1 if last else data[position + 1]
    return (
        byte > 126
        or byte == 61
        or (header and byte == 95)
        or (byte == 46 and line_length == 0 and (last or following in (10, 13, 0)))
        or (not istext and (byte == 13 or byte == 10))
        or ((byte == 9 or byte == 32) and last)
        or (byte < 33 and byte != 13 and byte != 10 and (quotetabs or (byte != 9 and byte != 32)))
    )


def b2a_qp(
    data: bytes, quotetabs: bool = False, istext: bool = True, header: bool = False
) -> bytes:
    """Encode a string using quoted-printable encoding.

    On encoding, when istext is set, newlines are not encoded, and white
    space at end of lines is.  When istext is not set, \\r and \\n (CR/LF)
    are both encoded.  When quotetabs is set, space and tabs are encoded.
    """
    length = len(data)
    # The line ends written are those of the first line: `\r\n` when it ends so.
    first_end = data.find(b"\n")
    crlf = first_end > 0 and data[first_end - 1] == 13
    encoded = bytearray()
    line_length = 0
    position = 0
    while position < length:
        byte = data[position]
        if _qp_quotes(data, position, line_length, (quotetabs, istext, header)):
            if line_length + 3 >= _MAXLINESIZE:
                _soft_break(encoded, crlf)
                line_length = 0
            encoded.append(61)
            _quoted(encoded, byte)
            position += 1
            line_length += 3
        elif istext and (
            byte == 10 or (position + 1 < length and byte == 13 and data[position + 1] == 10)
        ):
            line_length = 0
            # White space at the end of a line is written quoted.
            if len(encoded) > 0 and encoded[-1] in (32, 9):
                space = encoded[-1]
                encoded[-1] = 61
                _quoted(encoded, space)
            if crlf:
                encoded.append(13)
            encoded.append(10)
            position += 2 if byte == 13 else 1
        else:
            if (
                position + 1 != length
                and data[position + 1] != 10
                and line_length + 1 >= _MAXLINESIZE
            ):
                _soft_break(encoded, crlf)
                line_length = 0
            line_length += 1
            encoded.append(95 if header and byte == 32 else byte)
            position += 1
    return bytes(encoded)


def _crc_hqx_table() -> list[int]:
    """Returns the table of CRC-CCITT, of the polynomial 0x1021, by the byte."""
    table: list[int] = []
    for index in range(256):
        crc = index << 8
        for _ in range(8):
            crc = (crc << 1) ^ 0x1021 if crc & 0x8000 else crc << 1
        table.append(crc & 0xFFFF)
    return table


_CRC_HQX_TABLE = _crc_hqx_table()


def crc_hqx(data: bytes, crc: int, /) -> int:
    """Compute CRC-CCITT incrementally."""
    # CPython 3.15 takes any `int` and keeps its low bits, warning for one that fits in no
    # 32-bit integer, signed or unsigned.
    if crc < -0x80000000 or crc > 0xFFFFFFFF:
        import warnings

        warnings.warn("integer value out of range", DeprecationWarning, stacklevel=2)
    crc &= 0xFFFF
    for byte in data:
        crc = ((crc << 8) & 0xFF00) ^ _CRC_HQX_TABLE[(crc >> 8) ^ byte]
    return crc
