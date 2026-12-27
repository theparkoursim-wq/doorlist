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

We put 50 people on lists of five, with three photos each. Then we showed it their other photos and 250 strangers, made as small, dark and noisy as a cheap camera indoors. The limits were chosen with one group of people and tested on another.

| Width of the face | Strangers given a name | People on the list it did not recognise | People on the list called strangers |
|---|---|---|---|
| 64 points | 1 of 4,300 checks | 3% | 0% |
| 48 points | 0 of 4,300 checks | 5% | 0% |
| 32 points | 1 of 4,300 checks | 33% | 6% |

These are single pictures. The program asks for several that agree, and it does not judge faces under 40 points. The scripts are in [measure](measure), and the photos are from [LFW](https://vis-www.cs.umass.edu/lfw/), a public research set of press photos.

**What this does not show:** LFW has mostly adult men with light skin, and face recognition is known to work less well for some groups of people. Test it with the people who will use it. Never use it as the only reason to open a door, or to accuse someone.

## Privacy

- **Faces are remembered only for people on the list**, as 128 numbers for each photo. The photos are not kept.
- **People on the list are never photographed.** Only the other two answers save a picture, and if it turns out to be someone known, the picture is deleted.
- **Strangers' faces are never remembered.** They are compared while the person is in view, then forgotten.
- Visits and pictures are deleted after 7 days. Forgetting someone deletes their numbers at once, and their name leaves the visits within 7 days.
- After the models are downloaded, it only connects to your cameras.
- It asks if the person said yes before adding them. **Save a door sign** gives you a sign for visitors, in English and Spanish.

![A green sign with a camera: "Camera ahead. It recognises faces on our list. Other faces are not remembered. Pictures are deleted after 7 days." The same in Spanish](docs/sign.svg)

In many places the law treats faces as sensitive data, above all at work, in shops or where the camera sees the street. Check your rules first.

## Install

1. Install [ffmpeg](https://ffmpeg.org), which reads the cameras. On Windows: `winget install Gyan.FFmpeg`. On Ubuntu: `sudo apt install ffmpeg`.
2. Download doorlist, open it and press **Download the models** (58 MB, once).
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

**Your own alerts:** put an `alert.cmd` (Windows) or `alert.sh` (Linux) in the `doorlist` folder. It runs once for each visit that is not on the list, with the camera, the answer and the picture.

## Speed

On a laptop with an i7-13620H and no graphics card: finding people takes 90 ms, a face 42 ms, and comparing it 23 ms. One 1080p camera with nobody in view used 8% of one core, plus 11% for ffmpeg, and 93 MB of memory. A busy street with many people kept up at 5 pictures a second. It uses four cores at most, so several busy cameras will be studied less often.

## What has not been tested

- **A real security camera or webcam.** We used video files and a video sent over the local network.
- Real people walking to a real door. The test visits were made from photos, and the street video had faces too small to judge.
- The window on Linux. The tests pass there.
- **It can be fooled with a photo** of someone on the list. It does not check that the face is alive.
- It does not record video all day. For that, [Frigate](https://github.com/blakeblackshear/frigate) is excellent, and [Ninelives](https://github.com/xstor1/nineLivesNVR) is written in Rust.

## Made with

[YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) (MIT) finds faces, [SFace](https://github.com/opencv/opencv_zoo/tree/main/models/face_recognition_sface) (Apache 2.0) compares them and [YOLOX](https://github.com/Megvii-BaseDetection/YOLOX) (Apache 2.0) finds people, all through [rten](https://github.com/robertknight/rten). Its numbers match OpenCV's on the same picture. Font: Overpass (OFL). The code is [MIT](LICENSE).

## Español

**Un programa para cámaras de seguridad que sabe quién está en tu lista, y te avisa cuando no puede saberlo.** Funciona con las cámaras que ya tienes, en un computador normal con Windows o Linux, sin nube y sin tarjeta gráfica.

Da tres respuestas: el nombre, «no está en la lista» o «no se pudo ver la cara». Solo recuerda las caras de las personas de la lista, y nunca les toma fotos. De los demás guarda una foto de la visita durante 7 días, pero no recuerda su cara. Pide siempre permiso antes de agregar a alguien.

Todavía no se ha probado con una cámara de seguridad real, y se puede engañar con una foto. No lo uses como única razón para abrir una puerta ni para acusar a nadie.
