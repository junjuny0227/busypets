// 고양이 종 설정(초안, 사용자 승인 전). 몸 그리기는 art/fx/pets/_animal.js, 상태 연출은 _states.js에 있다.
// 줄무늬 있는 고양이: 뾰족한 귀(안은 분홍), 위로 휘는 긴 꼬리, 분홍 코와 ω 입, 밝은 볼과 가슴.
export const SPECIES = {
  id: "cat",
  name: "Cat",
  head: [8, 7], // 머리 반지름 [rx, ry](1배율)
  ears: "pointy",
  tail: "long",
  stripes: true,
  cheek: true,
  chest: true,
  socks: false,
  muzzle: false,
  collar: false,
  whiskers: true,
};
