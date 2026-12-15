// expect: 4-4=add 8-8=mul 10-10=none 13-13=Foo.bar 18-18=arrow 23-23=outer 27-27=none

function add(a, b) {
  return a + b;
}

function mul(a, b) {
  return a * b;
}

class Foo {
  bar(xs) {
    return xs.map((x) => x + 1).reduce((s, v) => s + v, 0);
  }
}

const arrow = (n) => {
  return n * 2;
};

function outer(xs) {
  return xs.map((x) => {
    return x * 2;
  });
}

const LIMIT = 10;
