// The Go part of the comparison, with the commands of ../src/main.rs.
//
//	clean <library> <from> <to>   sanitize the drawings of a directory into another
//	time <library> <from>         print how long it takes, once they are in memory
package main

import (
	"fmt"
	"log"
	"os"
	"path/filepath"
	"strings"
	"time"

	"github.com/microcosm-cc/bluemonday"
)

func allowed(name string) []string {
	names, err := os.ReadFile(filepath.Join("..", "allowed", name+".txt"))
	if err != nil {
		log.Fatal(err)
	}
	// It compares names in lower case.
	return strings.Fields(strings.ToLower(string(names)))
}

func policy() *bluemonday.Policy {
	policy := bluemonday.NewPolicy()
	policy.AllowElements(allowed("elements")...)
	policy.AllowNoAttrs().OnElements(allowed("elements")...)
	policy.AllowAttrs(allowed("attributes")...).Globally()
	policy.AllowRelativeURLs(true)
	policy.AllowDataURIImages()
	return policy
}

func main() {
	if len(os.Args) < 4 || os.Args[2] != "bluemonday" {
		log.Fatal("usage: clean bluemonday <from> <to> | time bluemonday <from>")
	}
	sanitize := policy().SanitizeBytes
	paths, err := filepath.Glob(filepath.Join(os.Args[3], "*.svg"))
	if err != nil {
		log.Fatal(err)
	}
	drawings := make([][]byte, len(paths))
	size := 0
	for index, path := range paths {
		if drawings[index], err = os.ReadFile(path); err != nil {
			log.Fatal(err)
		}
		size += len(drawings[index])
	}
	if os.Args[1] == "clean" {
		if err := os.MkdirAll(os.Args[4], 0o755); err != nil {
			log.Fatal(err)
		}
		for index, path := range paths {
			clean := sanitize(drawings[index])
			if err := os.WriteFile(filepath.Join(os.Args[4], filepath.Base(path)), clean, 0o644); err != nil {
				log.Fatal(err)
			}
		}
		return
	}
	round := func() time.Duration {
		start := time.Now()
		for _, svg := range drawings {
			sanitize(svg)
		}
		return time.Since(start)
	}
	// The best of the rounds that fit in three seconds, after one to warm up.
	best := round()
	for start := time.Now(); time.Since(start) < 3*time.Second; {
		best = min(best, round())
	}
	fmt.Printf("%.1f MB/s, %.1f µs a drawing\n", float64(size)/1e6/best.Seconds(), best.Seconds()*1e6/float64(len(drawings)))
}
