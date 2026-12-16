// 강아지 종 설정(초안, 사용자 승인 전). 몸 그리기는 art/fx/pets/_animal.js, 상태 연출은 _states.js에 있다.
// 늘어진 귀(몸보다 한 단계 어둡다), 짧게 서서 흔드는 꼬리, 앞으로 나온 밝은 주둥이와 까만 코, 흰 양말, 빨간 목줄과 노란 방울.
export const SPECIES = {
  id: "dog",
  name: "Dog",
  head: [7.5, 7], // 머리 반지름 [rx, ry](1배율)
  ears: "floppy",
  tail: "short",
  stripes: false,
  cheek: false,
  chest: true,
  socks: true,
  muzzle: true,
  collar: true,
  whiskers: false,
};
