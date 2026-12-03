package billing

import (
	"context"
	"crypto/hmac"
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"moonrise/server/internal/auth"
)

func sign(payload, secret string, ts int64) string {
	mac := hmac.New(sha256.New, []byte(secret))
	fmt.Fprintf(mac, "%d.%s", ts, payload)
	return fmt.Sprintf("t=%d,v1=%s", ts, hex.EncodeToString(mac.Sum(nil)))
}

func TestVerify(t *testing.T) {
	now := time.Unix(1_800_000_000, 0)
	body := `{"id":"evt_1"}`
	h := sign(body, "whsec_x", now.Unix())
	if !Verify([]byte(body), h, "whsec_x", now, 5*time.Minute) {
		t.Fatal("valid signature rejected")
	}
	if Verify([]byte(body+" "), h, "whsec_x", now, 5*time.Minute) {
		t.Fatal("tampered body accepted")
	}
	if Verify([]byte(body), h, "whsec_y", now, 5*time.Minute) {
		t.Fatal("wrong secret accepted")
	}
	if Verify([]byte(body), h, "whsec_x", now.Add(10*time.Minute), 5*time.Minute) {
		t.Fatal("stale signature accepted")
	}
	if Verify([]byte(body), "", "whsec_x", now, 5*time.Minute) {
		t.Fatal("missing header accepted")
	}
}

func TestCheckoutIsClosedUntilForSale(t *testing.T) {
	s := New(Config{SecretKey: "sk_test", WebhookSecret: "whsec_x", Prices: map[string]string{"moonrise": "price_1"}})
	r := httptest.NewRequest("POST", "/api/billing/checkout", strings.NewReader(`{"plan":"moonrise"}`))
	w := httptest.NewRecorder()
	s.checkout(w, r)
	if w.Code != http.StatusUnauthorized {
		t.Fatalf("anon: %d", w.Code)
	}
	r = r.WithContext(auth.WithUser(context.Background(), auth.User{Name: "ana"}))
	w = httptest.NewRecorder()
	s.checkout(w, r)
	if w.Code != http.StatusForbidden || !strings.Contains(w.Body.String(), "not_for_sale") {
		t.Fatalf("closed: %d %s", w.Code, w.Body.String())
	}
	w = httptest.NewRecorder()
	s.plans(w, httptest.NewRequest("GET", "/api/billing/plans", nil))
	if !strings.Contains(w.Body.String(), `"forSale":false`) {
		t.Fatalf("plans: %s", w.Body.String())
	}
}

func TestWebhookGrantsAndRevokesOnce(t *testing.T) {
	now := time.Unix(1_800_000_000, 0)
	s := New(Config{WebhookSecret: "whsec_x", Now: func() time.Time { return now }})
	post := func(body string) int {
		r := httptest.NewRequest("POST", "/api/billing/webhook", strings.NewReader(body))
		r.Header.Set("Stripe-Signature", sign(body, "whsec_x", now.Unix()))
		w := httptest.NewRecorder()
		s.webhook(w, r)
		return w.Code
	}
	done := `{"id":"evt_1","type":"checkout.session.completed","data":{"object":{"client_reference_id":"ana","customer":"cus_1","metadata":{"plan":"moonrise"}}}}`
	if post(done) != http.StatusOK || !s.Entitled("ana") {
		t.Fatal("checkout did not grant")
	}
	gone := `{"id":"evt_2","type":"customer.subscription.deleted","data":{"object":{"customer":"cus_1","status":"canceled","metadata":{"user":"ana"}}}}`
	if post(gone) != http.StatusOK || s.Entitled("ana") {
		t.Fatal("cancel did not revoke")
	}
	if post(done) != http.StatusOK || s.Entitled("ana") {
		t.Fatal("replayed event re-granted")
	}
	r := httptest.NewRequest("POST", "/api/billing/webhook", strings.NewReader(done))
	r.Header.Set("Stripe-Signature", "t=1,v1=00")
	w := httptest.NewRecorder()
	s.webhook(w, r)
	if w.Code != http.StatusBadRequest {
		t.Fatalf("unsigned: %d", w.Code)
	}
}
