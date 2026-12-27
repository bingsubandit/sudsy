package a

//go:build linux

//export F
func F() {}

//nolint
//text
^^ comment-space
//lint:ignore SA1019 reason
