// Prints the go/ast tree of each file in os.Args, positions left out, one JSON line per file:
// {"tree": ..., "comments": [...]} or {"error": ...}. Parentheses are dropped (the formatter may add or remove
// them), the specs of an import declaration are sorted (gofmt sorts imports); comments are compared apart.
package main

import (
	"encoding/json"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"os"
	"reflect"
	"sort"
)

var skipField = map[string]bool{"Doc": true, "Comment": true, "Comments": true, "Obj": true, "Scope": true, "Imports": true, "Unresolved": true, "GoVersion": true}
var posType = reflect.TypeOf(token.NoPos)

func walk(v reflect.Value) any {
	switch v.Kind() {
	case reflect.Interface, reflect.Ptr:
		if v.IsNil() {
			return nil
		}
		if p, ok := v.Interface().(*ast.ParenExpr); ok {
			return walk(reflect.ValueOf(p.X))
		}
		return walk(v.Elem())
	case reflect.Struct:
		out := []any{v.Type().Name()}
		for i := 0; i < v.NumField(); i++ {
			f := v.Type().Field(i)
			if skipField[f.Name] || f.Type == posType {
				continue
			}
			out = append(out, f.Name, walk(v.Field(i)))
		}
		if v.CanAddr() {
			if d, ok := v.Addr().Interface().(*ast.GenDecl); ok && d.Tok == token.IMPORT {
				specs := out[len(out)-1].([]any)
				sort.SliceStable(specs, func(a, b int) bool { return fmt.Sprint(specs[a]) < fmt.Sprint(specs[b]) })
			}
		}
		return out
	case reflect.Slice:
		out := []any{}
		for i := 0; i < v.Len(); i++ {
			out = append(out, walk(v.Index(i)))
		}
		return out
	case reflect.String:
		return v.String()
	case reflect.Bool:
		return v.Bool()
	case reflect.Int, reflect.Int64:
		if t, ok := v.Interface().(token.Token); ok {
			return t.String()
		}
		return v.Int()
	}
	return fmt.Sprint(v.Interface())
}

func main() {
	for _, f := range os.Args[1:] {
		src, err := os.ReadFile(f)
		var out any
		if err == nil {
			var file *ast.File
			file, err = parser.ParseFile(token.NewFileSet(), f, src, parser.ParseComments|parser.SkipObjectResolution)
			if err == nil {
				comments := []string{}
				for _, g := range file.Comments {
					for _, c := range g.List {
						comments = append(comments, c.Text)
					}
				}
				out = map[string]any{"tree": walk(reflect.ValueOf(file)), "comments": comments}
			}
		}
		if err != nil {
			out = map[string]any{"error": err.Error()}
		}
		b, _ := json.Marshal(out)
		fmt.Println(string(b))
	}
}
