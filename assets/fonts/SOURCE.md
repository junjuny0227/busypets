# 글꼴 출처

이름표와 말풍선 글자(계획 4 Task 3, `pet-render::text`)에 쓰는 픽셀 글꼴이다.

| 파일 | 내용 |
|---|---|
| `Galmuri11.ttf` | Galmuri11 Regular, 버전 **v2.40.4** |
| `OFL.txt` | 같은 릴리스의 `LICENSE.txt`를 이름만 바꿔 그대로 둔 것(저작권 줄과 SIL Open Font License 1.1 전문) |

- 저장소: https://github.com/quiple/galmuri (제작 Lee Minseo, quiple)
- 내려받은 URL: https://github.com/quiple/galmuri/releases/download/v2.40.4/Galmuri-v2.40.4.zip (2026-12-16, GitHub Releases의 latest)
- zip SHA-256: `c8b3d9861a62ae73c8b1178091401cd79994812437ef386413f6dd54856e60e7`
- `Galmuri11.ttf` SHA-256: `e24256f42e43713d2ea086a1e1669d78b968f5b3cc547e5c157f0606ffa5def1`
- 라이선스: SIL Open Font License 1.1(`OFL.txt`). 글꼴 파일은 고치지 않았다.

## 쓰는 크기

Galmuri11은 글자 높이가 11px이고 em이 12px(`unitsPerEm` 1200, 픽셀 하나가 100 단위)이다. 그래서 **12px**(`pet_render::text::GALMURI11_PX`)로 래스터해야 글꼴의 픽셀 격자와 맞아 coverage가 0과 255뿐이다. 11px로 래스터하면 획이 뭉개진다(테스트 `native_size_has_no_partial_coverage`).
