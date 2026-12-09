"""Render both documentary edits with captions and publication thumbnails."""
from concurrent.futures import ThreadPoolExecutor
import json
import re
import subprocess as sp
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

BASE = Path(__file__).parent
OUTPUT = BASE / "output"
WIDTH, HEIGHT = 1920, 1080
MINT = "#9cebc3"
AMBER = "#ffb976"
PALE = "#edf2ea"
MUTED = "#afc3c0"
MONO = "DejaVuSansMono.ttf"
BOLD = "DejaVuSans-Bold.ttf"
REGULAR = "DejaVuSans.ttf"
CHAPTERS = json.loads((BASE / "chapters.json").read_text())


def text(draw, xy, words, size, colour=PALE, face=REGULAR):
    draw.text(xy, words, fill=colour, font=ImageFont.truetype(face, size))


def background():
    image = Image.new("RGB", (WIDTH, HEIGHT), "#11191e")
    draw = ImageDraw.Draw(image)
    for x in range(8, WIDTH, 48):
        draw.line((x, 0, x, HEIGHT), fill="#1a282f")
    for y in range(24, HEIGHT, 48):
        draw.line((0, y, WIDTH, y), fill="#1a282f")
    draw.rectangle((0, 0, WIDTH, 71), fill="#10171b")
    draw.rectangle((0, 899, WIDTH, HEIGHT), fill="#10171b")
    draw.line((0, 71, WIDTH, 71), fill="#354a51", width=2)
    draw.line((0, 899, WIDTH, 899), fill="#354a51", width=2)
    return image, draw


def graph(draw, bbox, language, *, geometry=False):
    x, y, w, h = bbox
    draw.rounded_rectangle((x, y, x + w, y + h), 18, fill="#131f27", outline="#456166", width=2)
    edge = [(x + int(w*f), y + int(h*g)) for f, g in [(0.54, 0.06), (0.63, 0.33), (0.42, 0.61), (0.46, 0.93)]]
    draw.polygon([(x+20,y+20),*edge,(x+20,y+h-20)], fill="#263e3b")
    draw.polygon([*edge,(x+w-20,y+h-20),(x+w-20,y+20)], fill="#263e50")
    draw.line(edge, fill=MINT, width=5, joint="curve")
    bx, by = x + w*0.52, y + h*0.477
    px, py = bx + 73, by + 55
    r = 162
    draw.ellipse((px-r,py-r,px+r,py+r), fill="#a96b4a", outline=AMBER, width=2)
    draw.line(edge, fill=MINT, width=5, joint="curve")
    draw.line((px,py,bx,by), fill=PALE, width=6)
    draw.ellipse((px-9,py-9,px+9,py+9), fill=AMBER, outline="#1c2528", width=2)
    draw.rectangle((bx-7,by-7,bx+7,by+7), fill=PALE)
    labels = ("ZONE EDGE", "RECORDED POINT", "NEAREST WITNESS") if language == "en" else ("BORDE DE ZONA", "POSICIÓN REGISTRADA", "TESTIGO MÁS CERCANO")
    text(draw, (x+32,y+29), labels[0], 24, MINT, MONO)
    text(draw, (x+int(w*.52),y+int(h*.79)), labels[1], 23, AMBER, MONO)
    if geometry:
        text(draw, (x+32,y+int(h*.79)), labels[2], 23, PALE, MONO)


def capture(image, name, xy, limit):
    frame = Image.open(OUTPUT / "frames" / f"{name}.png").convert("RGB")
    frame.thumbnail(limit, Image.Resampling.LANCZOS)
    x = xy[0] + (limit[0] - frame.width) // 2
    y = xy[1] + (limit[1] - frame.height) // 2
    ImageDraw.Draw(image).rounded_rectangle((x-3,y-3,x+frame.width+3,y+frame.height+3), 9, outline="#546970", width=3)
    image.paste(frame, (x,y))


def frame(language, index, mode):
    image, draw = background()
    title = CHAPTERS[index][language][0]
    text(draw, (90, 22), "JOIN MARGIN", 28, MINT, MONO)
    text(draw, (1480, 25), f"{index+1:02} / {len(CHAPTERS):02}     {language.upper()}", 24, MUTED, MONO)
    if mode == "opening":
        text(draw, (90, 191), "2.94 m", 159, AMBER, BOLD)
        words = ["to the", "next sector."] if language == "en" else ["hasta el", "otro sector."]
        for i, line in enumerate(words):
            text(draw, (99, 395 + i*82), line, 75, PALE, BOLD)
        text(draw, (104, 642), "CAB-17  /  FIBRE" if language == "en" else "CAB-17  /  FIBRA", 27, MINT, MONO)
        graph(draw, (810, 154, 1010, 665), language)
    elif mode == "method":
        graph(draw, (82, 150, 1128, 655), language, geometry=True)
        words = ["01  Index the edges", "02  Find the closest", "03  Compare the radius"] if language == "en" else ["01  Indexa los bordes", "02  Halla el más cercano", "03  Compara con el radio"]
        for i, line in enumerate(words):
            text(draw, (1280, 275+i*121), line, 31, [MINT,PALE,AMBER][i], MONO)
    elif mode == "terminal":
        draw.rounded_rectangle((118, 165, 1802, 806), 18, fill="#10171e", outline="#456166", width=2)
        text(draw, (165, 212), "$ join-margin", 50, MINT, MONO)
        for i, line in enumerate([
            "--points fiber-points.geojson",
            "--zones fiber-zones.geojson",
            "--radius 12 --max-sensitive 0",
            "--witnesses witnesses.geojson > report.json",
        ]):
            text(draw, (174, 315+i*72), line, 36, PALE, MONO)
        text(draw, (175, 655), "6 sensitive   /   10 checked   /   exit code 2" if language == "en" else "6 sensibles   /   10 auditados   /   código de salida 2", 30, AMBER, MONO)
    elif mode == "closing":
        text(draw, (105, 235), "Join Margin", 147, MINT, BOLD)
        text(draw, (112, 465), "juaquicar.github.io/join-margin", 45, PALE, MONO)
        text(draw, (112, 571), "github.com/juaquicar/join-margin", 39, MUTED, MONO)
        text(draw, (115, 705), "RUST  /  WEBASSEMBLY  /  MIT", 32, AMBER, MONO)
    else:
        capture(image, mode, (90, 117), (1740, 726))
    text(draw, (92, 925), title, 53, PALE, BOLD)
    text(draw, (94, 1008), "A PROJECT BY JUANMA QUIJADA" if language == "en" else "UN PROYECTO DE JUANMA QUIJADA", 24, MUTED, MONO)
    target = OUTPUT / "frames" / f"{language}-{index}-{mode}.png"
    image.save(target)
    return image, target


def duration(path):
    return float(sp.check_output([
        "ffprobe", "-v", "error", "-show_entries", "format=duration",
        "-of", "default=noprint_wrappers=1:nokey=1", str(path),
    ]))


def ffmpeg(*args):
    sp.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", *map(str,args)], check=True)


def timed_captions(path, offset):
    def shift(match):
        h, m, s, ms = map(int, match.groups())
        full = offset + ((h*60+m)*60+s)*1000+ms
        return f"{full//3600000:02}:{full//60000%60:02}:{full//1000%60:02}.{full%1000:03}"
    return re.sub(r"(\d\d):(\d\d):(\d\d)\.(\d{3})", shift, path.read_text().split("\n",1)[1]).strip()


def render(language):
    fragments, captions = [], ["WEBVTT"]
    offset_ms = 0
    for i, chapter in enumerate(CHAPTERS):
        narration = OUTPUT / "audio" / f"{language}-{i}.mp3"
        seconds = duration(narration)
        length = (int((seconds + 0.72) * 25) + 1) / 25
        mode = chapter["visual"]
        modes = {"fiber":["fiber-zero","fiber-zoom"], "district":["district","geofence"]}.get(mode,[mode])
        stills = []
        for j, scene in enumerate(modes):
            image, path = frame(language, i, scene)
            if i == 0:
                image.resize((1280,720),Image.Resampling.LANCZOS).save(OUTPUT / f"join-margin-{language}-thumbnail.jpg",quality=92)
            clip = OUTPUT / f"{language}-{i}-{j}-video.mp4"
            # Gradual camera movement, reset on each cut.
            cut = round(length * 0.49 * 25) / 25
            span = length if len(modes) == 1 else (cut if j == 0 else length - cut)
            ffmpeg(
                "-loop", 1, "-framerate", 25, "-i", path,
                "-vf", "scale=2560:1440,zoompan=z='min(1.034,1+on*0.00006)':x='iw/2-iw/zoom/2':y='ih/2-ih/zoom/2':d=1:s=1920x1080:fps=25",
                "-frames:v", round(span*25),
                "-an", "-c:v", "libx264", "-threads", 2, "-preset", "ultrafast", "-crf", 23,
                "-pix_fmt", "yuv420p", clip,
            )
            stills.append(f"file '{clip.name}'")
        source = OUTPUT / f"{language}-{i}-visuals.txt"
        source.write_text("\n".join(stills) + "\n")
        fragment = OUTPUT / f"{language}-{i}-chapter.mp4"
        ffmpeg("-f","concat","-safe","0","-i",source,"-i",narration,
               "-af","adelay=220:all=1,apad","-t",f"{length:.2f}","-c:v","copy","-c:a","aac","-b:a","128k","-ar","48000",fragment)
        fragments.append(f"file '{fragment.name}'")
        captions.append(timed_captions(narration.with_suffix(".vtt"), offset_ms + 220))
        offset_ms += round(length * 1000)
    playlist = OUTPUT / f"{language}-chapters.txt"
    playlist.write_text("\n".join(fragments) + "\n")
    vtt = OUTPUT / f"join-margin-{language}.vtt"
    vtt.write_text("\n\n".join(captions) + "\n")
    ffmpeg("-f","concat","-safe","0","-i",playlist,"-i",vtt,
           "-map","0:v","-map","0:a","-map","1:s","-c","copy","-c:s","mov_text",
           "-metadata:s:s:0", f"language={'eng' if language == 'en' else 'spa'}",
           "-disposition:s:0","0","-movflags","+faststart",OUTPUT / f"join-margin-{language}.mp4")


if __name__ == "__main__":
    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(render, ("en", "es")))
