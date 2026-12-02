package invites

import (
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"
)

func post(s *Store, body, ip string) int {
	r := httptest.NewRequest("POST", "/api/invites", strings.NewReader(body))
	r.RemoteAddr = ip + ":5000"
	w := httptest.NewRecorder()
	s.ServeHTTP(w, r)
	return w.Code
}

func TestNormalize(t *testing.T) {
	for in, want := range map[string]bool{
		"a@b.co":           true,
		" Trader@Moon.io ": true,
		"no-at":            false,
		"a@b":              false,
		"<a@b.co>":         false,
		"a b@c.io":         false,
		"":                 false,
	} {
		if _, ok := Normalize(in); ok != want {
			t.Errorf("%q: got %v", in, ok)
		}
	}
}

func TestRequestQueuesOnceAndRateLimits(t *testing.T) {
	now := time.Unix(1000, 0)
	s := New(func() time.Time { return now })
	if c := post(s, `{"email":"a@b.co"}`, "10.0.0.1"); c != http.StatusAccepted {
		t.Fatalf("first: %d", c)
	}
	if c := post(s, `{"email":"A@B.co"}`, "10.0.0.1"); c != http.StatusAccepted {
		t.Fatalf("duplicate must look the same: %d", c)
	}
	if c := post(s, `{"email":"bad"}`, "10.0.0.1"); c != http.StatusUnprocessableEntity {
		t.Fatalf("invalid: %d", c)
	}
	if c := post(s, `{"email":"c@d.co"}`, "10.0.0.1"); c != http.StatusTooManyRequests {
		t.Fatalf("fourth in a minute: %d", c)
	}
	if c := post(s, strings.Repeat("x", 2000), "10.0.0.2"); c != http.StatusBadRequest {
		t.Fatalf("huge body: %d", c)
	}
	if s.Len() != 1 {
		t.Fatalf("queue: %d", s.Len())
	}
	now = now.Add(2 * time.Minute)
	if c := post(s, `{"email":"c@d.co"}`, "10.0.0.1"); c != http.StatusAccepted {
		t.Fatalf("after window: %d", c)
	}
}
