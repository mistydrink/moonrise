package app

import (
	"context"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/coder/websocket"

	"moonrise/server/internal/auth"
)

type clock struct{ t time.Time }

func (c *clock) now() time.Time { return c.t }

func setup(t *testing.T) (*App, *httptest.Server, *clock) {
	t.Helper()
	c := &clock{t: time.Unix(1_800_000_000, 0)}
	a, err := New(Config{
		Seed: 1,
		Auth: auth.Config{Invites: map[string]string{auth.HashCode("moon-code"): "ren", auth.HashCode("sun-code"): "kai"}, TTL: time.Hour, Now: c.now},
		Tick: 10 * time.Millisecond,
	})
	if err != nil {
		t.Fatal(err)
	}
	srv := httptest.NewServer(a)
	t.Cleanup(srv.Close)
	host := strings.TrimPrefix(srv.URL, "http://")
	a.cfg.Origins = []string{host}
	return a, srv, c
}

func do(t *testing.T, method, url, body string, cookie *http.Cookie) *http.Response {
	t.Helper()
	req, _ := http.NewRequest(method, url, strings.NewReader(body))
	if cookie != nil {
		req.AddCookie(cookie)
	}
	res, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { res.Body.Close() })
	return res
}

func sessionCookie(res *http.Response) *http.Cookie {
	for _, c := range res.Cookies() {
		if c.Name == auth.CookieName {
			return c
		}
	}
	return nil
}

func readAll(t *testing.T, res *http.Response) string {
	t.Helper()
	b := new(strings.Builder)
	buf := make([]byte, 4096)
	for {
		n, err := res.Body.Read(buf)
		b.Write(buf[:n])
		if err != nil {
			return b.String()
		}
	}
}

func TestNoSessionIsValid(t *testing.T) {
	_, srv, _ := setup(t)
	if res := do(t, "GET", srv.URL+"/api/session", "", nil); res.StatusCode != http.StatusNoContent {
		t.Fatalf("got %d", res.StatusCode)
	}
	body := readAll(t, do(t, "GET", srv.URL+"/api/snapshot", "", nil))
	if !strings.Contains(body, "t MNQ ") || strings.Contains(body, "\nc ") {
		t.Fatalf("snapshot without session: %q", body)
	}
}

func TestSignInFlowAndExpiry(t *testing.T) {
	_, srv, clk := setup(t)
	res := do(t, "POST", srv.URL+"/api/session", `{"code":"moon-code"}`, nil)
	ck := sessionCookie(res)
	if res.StatusCode != http.StatusOK || ck == nil || !ck.HttpOnly {
		t.Fatalf("sign in: %d %+v", res.StatusCode, ck)
	}
	if res := do(t, "GET", srv.URL+"/api/session", "", ck); res.StatusCode != http.StatusOK {
		t.Fatalf("session: %d", res.StatusCode)
	}
	if body := readAll(t, do(t, "GET", srv.URL+"/api/snapshot", "", ck)); !strings.Contains(body, "c 1 ") {
		t.Fatalf("callouts missing: %q", body)
	}
	clk.t = clk.t.Add(2 * time.Hour)
	res = do(t, "GET", srv.URL+"/api/session", "", ck)
	if res.StatusCode != http.StatusNoContent {
		t.Fatalf("expired: %d", res.StatusCode)
	}
	if c := sessionCookie(res); c == nil || c.MaxAge >= 0 {
		t.Fatalf("expired cookie not cleared: %+v", c)
	}
	forged := &http.Cookie{Name: auth.CookieName, Value: strings.Repeat("a", 43)}
	if res := do(t, "GET", srv.URL+"/api/session", "", forged); res.StatusCode != http.StatusNoContent {
		t.Fatalf("forged: %d", res.StatusCode)
	}
}

func TestSignInRejectsAndRateLimits(t *testing.T) {
	_, srv, _ := setup(t)
	cases := []struct {
		body string
		want int
	}{
		{`{"code":"nope"}`, 401},
		{`{"code":""}`, 400},
		{`not json`, 400},
		{`{"code":"` + strings.Repeat("x", 5000) + `"}`, 400},
	}
	for _, c := range cases {
		if res := do(t, "POST", srv.URL+"/api/session", c.body, nil); res.StatusCode != c.want {
			t.Fatalf("%q: got %d want %d", c.body[:min(20, len(c.body))], res.StatusCode, c.want)
		}
	}
	do(t, "POST", srv.URL+"/api/session", `{"code":"nope"}`, nil)
	if res := do(t, "POST", srv.URL+"/api/session", `{"code":"moon-code"}`, nil); res.StatusCode != http.StatusTooManyRequests {
		t.Fatalf("rate limit: %d", res.StatusCode)
	}
}

func TestStreamOriginAndLimits(t *testing.T) {
	a, srv, _ := setup(t)
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	go a.Run(ctx)
	ws := "ws" + strings.TrimPrefix(srv.URL, "http") + "/api/stream"

	_, res, err := websocket.Dial(ctx, ws, &websocket.DialOptions{HTTPHeader: http.Header{"Origin": {"https://evil.example"}}})
	if err == nil || res == nil || res.StatusCode != http.StatusForbidden {
		t.Fatalf("foreign origin accepted: %v", err)
	}

	var conns []*websocket.Conn
	for i := range 5 {
		c, res, err := websocket.Dial(ctx, ws, &websocket.DialOptions{HTTPHeader: http.Header{"Origin": {srv.URL}}})
		if i == 4 {
			if err == nil || res.StatusCode != http.StatusTooManyRequests {
				t.Fatalf("per-ip limit not enforced: %v", err)
			}
			break
		}
		if err != nil {
			t.Fatal(err)
		}
		conns = append(conns, c)
	}
	_, msg, err := conns[0].Read(ctx)
	if err != nil || !strings.HasPrefix(string(msg), "h ") {
		t.Fatalf("hello: %q %v", msg, err)
	}
	_, msg, err = conns[0].Read(ctx)
	if err != nil || !strings.HasPrefix(string(msg), "t ") {
		t.Fatalf("tick: %q %v", msg, err)
	}
	for _, c := range conns {
		c.Close(websocket.StatusNormalClosure, "")
	}
	deadline := time.Now().Add(2 * time.Second)
	for a.Hub.Count() != 0 && time.Now().Before(deadline) {
		time.Sleep(10 * time.Millisecond)
	}
	if n := a.Hub.Count(); n != 0 {
		t.Fatalf("leaked subscribers: %d", n)
	}
}

func TestUnknownAPIAndMethods(t *testing.T) {
	_, srv, _ := setup(t)
	if res := do(t, "GET", srv.URL+"/api/nope", "", nil); res.StatusCode != http.StatusNotFound {
		t.Fatalf("%d", res.StatusCode)
	}
	if res := do(t, "PUT", srv.URL+"/api/session", "", nil); res.StatusCode != http.StatusMethodNotAllowed {
		t.Fatalf("%d", res.StatusCode)
	}
	res := do(t, "GET", srv.URL+"/api/session", "", nil)
	if res.Header.Get("Content-Security-Policy") == "" || res.Header.Get("X-Content-Type-Options") != "nosniff" {
		t.Fatal("security headers missing")
	}
}

func TestPostCallout(t *testing.T) {
	_, srv, _ := setup(t)
	line := "c 1 1 spoof L NVDA 18000 19000\n"
	if res := do(t, "POST", srv.URL+"/api/callouts", line, nil); res.StatusCode != http.StatusUnauthorized {
		t.Fatalf("anon: %d", res.StatusCode)
	}
	ck := sessionCookie(do(t, "POST", srv.URL+"/api/session", `{"code":"moon-code"}`, nil))
	res := do(t, "POST", srv.URL+"/api/callouts", line, ck)
	body := readAll(t, res)
	if res.StatusCode != http.StatusCreated || !strings.Contains(body, " ren L NVDA 18000 19000") || strings.Contains(body, "spoof") {
		t.Fatalf("post: %d %q", res.StatusCode, body)
	}
	for _, bad := range []string{"c 1 1 x L NVDA 19000 18000\n", "c 1 1 x Q NVDA 1 2\n", "c 1 1 x L nvda 1 2\n", "junk", "c 1 1 x L NVDA 0 5\n"} {
		if res := do(t, "POST", srv.URL+"/api/callouts", bad, ck); res.StatusCode != http.StatusBadRequest {
			t.Fatalf("%q: %d", bad, res.StatusCode)
		}
	}
	if snap := readAll(t, do(t, "GET", srv.URL+"/api/snapshot", "", ck)); !strings.Contains(snap, " ren L NVDA 18000 19000") {
		t.Fatalf("not in snapshot")
	}
}
