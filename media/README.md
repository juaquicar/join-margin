# Documentary sources

The films use browser captures of the synthetic examples, original diagrams and TTS narration. Both language scripts are in [chapters.json](chapters.json). The MP4s and captions are provided as GitHub release assets.

To regenerate locally, serve `docs/` on port 8765, install Google Chrome and FFmpeg, and run these commands from the repository root. Narration uses the online Edge TTS service and sends only the published script.

```sh
uv run --no-project --with playwright python media/capture.py
uv run --no-project --with edge-tts python media/narrate.py
uv run --no-project --with pillow python media/render.py
```
