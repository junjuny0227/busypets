# 글꼴 출처

이름표와 말풍선 글자(계획 4 Task 3, `pet-render::text`)에 쓰는 픽셀 글꼴이다.

| 파일 | 내용 |
|---|---|
| `Galmuri11.bdf` | Galmuri11 Regular 비트맵 글꼴(BDF 2.1), 버전 **v2.40.4** |
| `OFL.txt` | 같은 릴리스의 `LICENSE.txt`를 이름만 바꿔 그대로 둔 것(저작권 줄과 SIL Open Font License 1.1 전문) |

- 저장소: https://github.com/quiple/galmuri (제작 Lee Minseo, quiple)
- 내려받은 URL: https://github.com/quiple/galmuri/releases/download/v2.40.4/Galmuri-v2.40.4.zip (2026-12-16, GitHub Releases의 latest)
- zip SHA-256: `c8b3d9861a62ae73c8b1178091401cd79994812437ef386413f6dd54856e60e7`
- `Galmuri11.bdf` SHA-256: `98716d08aa5762e6ce440d5a757d107cb5d3f32a53861878be06c00aacc23304` (zip 안의 파일 그대로)
- 라이선스: SIL Open Font License 1.1(`OFL.txt`). 글꼴 파일은 고치지 않았다.

## 쓰는 크기와 TTF 대신 BDF를 쓰는 이유

BDF는 글꼴의 픽셀을 그대로 담은 비트맵이라 래스터 없이 제 크기로만 그린다. 픽셀 크기는 `FONT_ASCENT` 14 + `FONT_DESCENT` 2 = **16px**(`pet_render::text::GALMURI11_PX`)이고 한글 advance는 12px, 영문 대부분 8px이다.

처음에는 같은 릴리스의 `Galmuri11.ttf`를 fontdue로 래스터했지만, fontdue가 글리프 20,968개의 외곽선을 모두 미리 읽어 앱 physical footprint가 1.1MB → 54.6MB로 늘었다(앱 예산 50MB). BDF는 글리프 색인과 줄마다 묶은 비트맵만 들고 있어 읽은 뒤 힙이 약 0.77MB다(테스트 `parsed_font_is_small`).
