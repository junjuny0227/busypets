// expect: 4-4=add 8-8=mul 10-10=none 13-13=Foo.bar 18-18=arrow 23-23=outer 27-27=none

function add(a: number, b: number): number {
  return a + b;
}

function mul(a: number, b: number): number {
  return a * b;
}

class Foo {
  bar(xs: number[]): number {
    return xs.map((x) => x + 1).reduce((s, v) => s + v, 0);
  }
}

const arrow = (n: number): number => {
  return n * 2;
};

function outer(xs: number[]): number[] {
  return xs.map((x) => {
    return x * 2;
  });
}

const LIMIT = 10;
