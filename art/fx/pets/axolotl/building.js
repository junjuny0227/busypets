// 우파루파 building. 연출은 _states.js, 몸은 _axolotl.js. bake.mjs가 복사한 자리 기준으로 import한다.
import { makeState } from "./_states.js";

export const { meta, draw, drawBack } = makeState("building");
