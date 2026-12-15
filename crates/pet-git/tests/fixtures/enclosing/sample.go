// expect: 5-5=add 9-9=mul 2-2=none 15-15=Foo.Bar 20-20=outer 25-25=none
package main

func add(a, b int) int {
	return a + b
}

func mul(a, b int) int {
	return a * b
}

type Foo struct{}

func (f *Foo) Bar(xs []int) int {
	return len(xs)
}

func outer(xs []int) int {
	f := func(x int) int {
		return x * 2
	}
	return f(xs[0])
}

const limit = 10
