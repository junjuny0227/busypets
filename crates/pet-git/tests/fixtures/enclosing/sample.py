# expect: 4-4=add 8-8=mul 6-6=none 13-13=Foo.bar 17-17=outer 21-21=none

def add(a, b):
    return a + b


def mul(a, b):
    return a * b


class Foo:
    def bar(self, xs):
        return sum(x + 1 for x in xs)


def outer(xs):
    f = lambda x: x * 2
    return [f(x) for x in xs]


LIMIT = 10
