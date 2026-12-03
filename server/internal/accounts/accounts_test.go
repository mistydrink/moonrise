package accounts

import (
	"context"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"moonrise/server/internal/auth"
)

type box struct{ last string }

func (b *box) Send(_ context.Context, to, subject, text string) error {
	b.last = text
	return nil
}

func (b *box) link() string {
	i := strings.Index(b.last, "http")
	j := strings.IndexByte(b.last[i:], '\n')
	return b.last[i : i+j]
}

func setup(t *testing.T, path string) (*Store, *box, *[]string) {
	mail := &box{}
	issued := &[]string{}
	s, err := New(Config{Path: path, Site: "https://moon.test", Mail: mail, Issue: func(w http.ResponseWriter, name string) error {
		*issued = append(*issued, name)
		return nil
	}})
	if err != nil {
		t.Fatal(err)
	}
	return s, mail, issued
}

func call(h http.HandlerFunc, method, target, body string) *httptest.ResponseRecorder {
	r := httptest.NewRequest(method, target, strings.NewReader(body))
	r.RemoteAddr = "10.1.1.1:9"
	w := httptest.NewRecorder()
	h(w, r)
	return w
}

func TestInviteConfirmSignInAndPersist(t *testing.T) {
	path := filepath.Join(t.TempDir(), "accounts.json")
	s, mail, issued := setup(t, path)
	if w := call(s.request, "POST", "/api/invites", `{"email":"Ana@Example.com","plan":"moonrise"}`); w.Code != http.StatusAccepted {
		t.Fatalf("request: %d", w.Code)
	}
	link := mail.link()
	if !strings.HasPrefix(link, "https://moon.test/api/invites/confirm?t=") {
		t.Fatalf("link: %q", link)
	}
	mail.last = ""
	if w := call(s.request, "POST", "/api/invites", `{"email":"ana@example.com"}`); w.Code != http.StatusAccepted || mail.last != "" {
		t.Fatal("resent within the gap")
	}
	w := call(s.confirm, "GET", strings.TrimPrefix(link, "https://moon.test"), "")
	if w.Code != http.StatusSeeOther || !strings.HasSuffix(w.Header().Get("Location"), "/account.html") || len(*issued) != 1 || (*issued)[0] != "ana@example.com" {
		t.Fatalf("confirm: %d %s %v", w.Code, w.Header().Get("Location"), *issued)
	}
	if w := call(s.confirm, "GET", strings.TrimPrefix(link, "https://moon.test"), ""); !strings.Contains(w.Header().Get("Location"), "expired") {
		t.Fatal("confirm link reused")
	}
	if w := call(s.signin, "POST", "/api/signin", `{"email":"ana@example.com"}`); w.Code != http.StatusAccepted {
		t.Fatalf("signin: %d", w.Code)
	}
	login := strings.TrimPrefix(mail.link(), "https://moon.test")
	if w := call(s.verify, "GET", login, ""); w.Code != http.StatusSeeOther || len(*issued) != 2 {
		t.Fatalf("verify: %d", w.Code)
	}
	if w := call(s.verify, "GET", login, ""); !strings.Contains(w.Header().Get("Location"), "expired") {
		t.Fatal("login link reused")
	}
	again, _, _ := setup(t, path)
	a := again.acc["ana@example.com"]
	if a == nil || a.Confirmed.IsZero() || a.Plan != "moonrise" {
		t.Fatalf("not persisted: %+v", a)
	}
	r := httptest.NewRequest("GET", "/api/account", nil).WithContext(auth.WithUser(context.Background(), auth.User{Name: "ana@example.com"}))
	rec := httptest.NewRecorder()
	again.account(rec, r)
	if !strings.Contains(rec.Body.String(), `"position":1`) {
		t.Fatalf("account: %s", rec.Body.String())
	}
}

func TestSigninForUnknownEmailSendsNoLink(t *testing.T) {
	s, mail, issued := setup(t, "")
	if w := call(s.signin, "POST", "/api/signin", `{"email":"who@example.com"}`); w.Code != http.StatusAccepted {
		t.Fatalf("signin: %d", w.Code)
	}
	if strings.Contains(mail.last, "/api/signin/verify") || len(*issued) != 0 {
		t.Fatal("unknown email got a sign-in link")
	}
}

func TestHoneypotAndLimits(t *testing.T) {
	s, mail, _ := setup(t, "")
	if w := call(s.request, "POST", "/api/invites", `{"email":"bot@example.com","company":"x"}`); w.Code != http.StatusAccepted || mail.last != "" || len(s.acc) != 0 {
		t.Fatal("honeypot stored a bot")
	}
	if w := call(s.request, "POST", "/api/invites", `{"email":"nope"}`); w.Code != http.StatusUnprocessableEntity {
		t.Fatalf("invalid: %d", w.Code)
	}
	codes := []int{}
	for i := 0; i < 6; i++ {
		codes = append(codes, call(s.request, "POST", "/api/invites", `{"email":"x@example.com"}`).Code)
	}
	if codes[len(codes)-1] != http.StatusTooManyRequests {
		t.Fatalf("no ip limit: %v", codes)
	}
	if _, err := New(Config{Path: filepath.Join(t.TempDir(), "x.json"), Now: func() time.Time { return time.Unix(0, 0) }}); err != nil {
		t.Fatal(err)
	}
}
