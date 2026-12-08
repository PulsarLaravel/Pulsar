package models

import (
	"context"
	"strconv"
	"time"

	"go.laravel.com/auth"
)

type User struct {
	ID              int64      `json:"id"`
	Name            string     `json:"name"`
	Email           string     `json:"email"`
	EmailVerifiedAt *time.Time `json:"email_verified_at"`
	Password        string     `json:"-"`
	RememberToken   *string    `json:"-"`
	CompanyID       *int64     `json:"company_id"`
	Title           string     `json:"title" db:",default"`
	Phone           string     `json:"phone" db:",default"`
	Preferences     string     `json:"preferences" db:",default"`
	CreatedAt       time.Time  `json:"created_at"`
	UpdatedAt       time.Time  `json:"updated_at"`

	Company *Company `json:"company,omitzero" model:"belongs_to"`
}

func CurrentUser(ctx context.Context) *User {
	return auth.User[User](ctx)
}

// PanelNotificationID identifies the user to Pulsar's notification channel.
func (user User) PanelNotificationID() string {
	return strconv.FormatInt(user.ID, 10)
}
