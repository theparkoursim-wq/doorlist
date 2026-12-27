# doorlist

**A security camera program that knows who is on your list, and says so when it cannot tell.** It works with the cameras you have, on an ordinary Windows or Linux computer. No cloud, no account, no graphics card.

[![test](https://github.com/theparkoursim-wq/doorlist/actions/workflows/test.yml/badge.svg)](https://github.com/theparkoursim-wq/doorlist/actions/workflows/test.yml) · [Español](#español)

![The doorlist window, painted like green road signs. A large yellow sign says "Not on the list". Below it, two white figures stand at a front door: one is labelled Ana, the other Not on the list](docs/window.png)

*An invented front door. See it with `doorlist demo`.*

**[Download for Windows or Linux](https://github.com/theparkoursim-wq/doorlist/releases/latest)**

## Three answers, not two

Camera programs that recognise faces often give the wrong name when a face is blurred, far away or turned. doorlist has a third answer for that:

| Sign | Meaning |
|---|---|
| **Green, with a name** | At least three clear looks agree that it is this person |
| **Yellow, "Not on the list"** | Their face was clear, and it is nobody on the list |
| **Orange, "Could not see the face"** | Someone is there, but there is not enough to say who |

## How often is it wrong?

We put 100 people on lists of five, with three photos each. Then we showed it up to four other photos of each person, made as small, dark and noisy as a cheap camera indoors, and judged them together, as the program does.

| Width of the face | People on the list, named correctly | Strangers given a name | Strangers it could not decide on |
|---|---|---|---|
| 64 points | 100 of 100 | 0 of 1,900 | 52 of 1,900 |
| 48 points | 100 of 100 | 0 of 1,900 | 32 of 1,900 |

For the strangers, each person was compared with every list they are not on. We chose the way of judging after trying two on these same photos, so expect real results to be somewhat worse.

One picture alone is less reliable: at 48 points it misses 5% of the people on the list, and in 4,300 checks at each of three sizes, a stranger got a name twice. That is why it waits for at least three. It also skips faces under 40 points, and those that are turned, dark or blurred. In a sample of about 500 of these photos it skipped 5% at 64 points and 30% at 48.

The scripts are in [measure](measure), and the photos are from [LFW](https://vis-www.cs.umass.edu/lfw/), a public research set of press photos.

**What this does not show:** LFW has mostly adult men with light skin, and face recognition is known to work less well for some groups of people. Test it with the people who will use it. Never use it as the only reason to open a door, or to accuse someone.

## Privacy

- **Faces are remembered only for people on the list**, as 128 numbers for each photo. The photos are not kept.
- **Visits by people on the list save no picture.** The other two answers save a picture of that visitor only. If they turn out to be on the list, it is deleted. If someone already recognised is next to them, their face is covered.
- **Strangers' faces are never remembered.** They are compared while the person is in view, then forgotten.
- Visits and pictures are deleted after 7 days. Forgetting someone deletes their numbers at once, and their name leaves the visits within 7 days.
- After the models are downloaded, it only connects to your cameras.
- It asks if the person said yes before adding them. **Save a door sign** gives you a sign for visitors, in English and Spanish.

![A green sign with a camera: "Camera ahead. It recognises faces on our list. Other faces are not remembered. Pictures are deleted after 7 days." The same in Spanish](docs/sign.svg)

In many places the law treats faces as sensitive data, above all at work, in shops or where the camera sees the street. Check your rules first.

## Install

1. Install [ffmpeg](https://ffmpeg.org) 5 or newer, which reads the cameras. On Windows: `winget install Gyan.FFmpeg`. On Ubuntu 24.04: `sudo apt install ffmpeg`.
2. Download doorlist, open it and press **Download the models** (59 MB, once).
3. Write your cameras in `cameras.txt`, in the `doorlist` folder of your user folder:

```
Front door = rtsp://user:password@192.168.1.20/stream1
Desk = webcam:Integrated Camera
```

4. Press **Add someone** and drop 3 to 10 photos.

The camera's password is kept in that file as plain text, so use a camera user that can only watch.

## Without the window

```sh
doorlist watch                                    # watch, and print each visit
doorlist check visit.mp4                          # who appears in a video
doorlist add "Ana" 1.jpg 2.jpg 3.jpg --agreed     # put someone on the list
doorlist remove "Ana"                             # forget them
```

**Your own alerts:** put an `alert.cmd` (Windows) or `alert.sh` (Linux) in the `doorlist` folder. It runs once for each visit that is not on the list, with the camera, the answer and the picture. Someone on the list who takes more than six seconds to show their face can set it off too.

## Speed

On a laptop with an i7-13620H and no graphics card: finding people takes 90 ms, a face 42 ms, and comparing it 23 ms. One 1080p camera with nobody in view used 8% of one core, plus 11% for ffmpeg, and 93 MB of memory. A street video with many people only just kept up, at 5 pictures a second. It uses four cores at most, so several busy cameras will be studied less often.

## What has not been tested

- **A real security camera or webcam.** We used video files, and a small program that acts like an RTSP camera with a password.
- Real people walking to a real door. The test visits were made from photos, and the street video had faces too small to judge.
- The window on Linux, and `alert.sh`. The tests pass there.
- The text commands typed in a Windows terminal. We ran them from scripts. If `doorlist watch` prints nothing for you, please open an issue.
- **It can be fooled with a photo** of someone on the list. It does not check that the face is alive.
- It does not record video all day. For that, [Frigate](https://github.com/blakeblackshear/frigate) is excellent, and [Ninelives](https://github.com/xstor1/nineLivesNVR) is written in Rust.

## Made with

[YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) (MIT) finds faces, [SFace](https://github.com/opencv/opencv_zoo/tree/main/models/face_recognition_sface) (Apache 2.0) compares them and [YOLOX](https://github.com/Megvii-BaseDetection/YOLOX) (Apache 2.0) finds people, all through [rten](https://github.com/robertknight/rten). Its numbers match OpenCV's on the same picture. Font: Overpass (OFL). The code is [MIT](LICENSE).

## Español

**Un programa para cámaras de seguridad que sabe quién está en tu lista, y te avisa cuando no puede saberlo.** Funciona con las cámaras que ya tienes, en un computador normal con Windows o Linux, sin nube y sin tarjeta gráfica.

Da tres respuestas: el nombre, «no está en la lista» o «no se pudo ver la cara». Solo recuerda las caras de las personas de la lista, y sus visitas no guardan foto. De los demás guarda una foto de la visita durante 7 días, pero no recuerda su cara. Pide siempre permiso antes de agregar a alguien.

Todavía no se ha probado con una cámara de seguridad real, y se puede engañar con una foto. No lo uses como única razón para abrir una puerta ni para acusar a nadie.
