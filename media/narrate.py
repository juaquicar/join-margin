"""Generate TTS narration and word-timed WebVTT subtitles for each chapter."""
import asyncio
import json
from pathlib import Path

import edge_tts

ROOT = Path(__file__).parent
OUTPUT = ROOT / "output" / "audio"
VOICES = {"en": "en-US-GuyNeural", "es": "es-ES-AlvaroNeural"}


async def main():
    OUTPUT.mkdir(parents=True, exist_ok=True)
    chapters = json.loads((ROOT / "chapters.json").read_text())
    for i, chapter in enumerate(chapters):
        await asyncio.gather(*(narrate(i, lang, chapter[lang][1]) for lang in VOICES))


async def narrate(index, language, text):
    stem = OUTPUT / f"{language}-{index}"
    if all(stem.with_suffix(ext).exists() for ext in (".mp3", ".vtt")):
        return
    sub = edge_tts.SubMaker()
    for attempt in range(3):
        try:
            tts = edge_tts.Communicate(text, VOICES[language], rate="-5%", boundary="WordBoundary")
            with stem.with_suffix(".tmp").open("wb") as target:
                async for chunk in tts.stream():
                    if chunk["type"] == "audio":
                        target.write(chunk["data"])
                    elif chunk["type"] == "WordBoundary":
                        sub.feed(chunk)
            stem.with_suffix(".tmp").replace(stem.with_suffix(".mp3"))
            stem.with_suffix(".vtt").write_text(subtitles(sub))
            return
        except (OSError, edge_tts.exceptions.EdgeTTSException):
            if attempt == 2:
                raise
            sub = edge_tts.SubMaker()
            await asyncio.sleep(attempt + 1)


def subtitles(sub):
    cues = sub.cues
    result = ["WEBVTT\n"]
    def timestamp(time):
        ms = round(time.total_seconds() * 1000)
        return f"{ms // 3600000:02}:{ms // 60000 % 60:02}:{ms // 1000 % 60:02}.{ms % 1000:03}"
    for i in range(0, len(cues), 7):
        group = cues[i:i + 7]
        result.append(f"{timestamp(group[0].start)} --> {timestamp(group[-1].end)}\n" + " ".join(c.content for c in group) + "\n")
    return "\n".join(result)


if __name__ == "__main__":
    asyncio.run(main())
