package activity

import (
	"context"
	"database/sql"
	"database/sql/driver"
	"errors"
	"strings"
	"testing"

	"go.laravel.com/db"
	"go.laravel.com/model"
)

// offline is a database driver that compiles SQLite SQL and never connects.
type offline struct{}

func (offline) Schemes() []string { return []string{"offline"} }

func (offline) Open(db.Config) (*sql.DB, db.Dialect, error) {
	return sql.OpenDB(offline{}), db.SQLite, nil
}

func (offline) Failure(error) db.Failure { return db.OtherFailure }

func (offline) Code(error) string { return "" }

func (offline) Connect(context.Context) (driver.Conn, error) {
	return nil, errors.New("offline: no database")
}

func (offline) Driver() driver.Driver { return nil }

// A scope narrows rows and never orders them: the list's order is the
// resource's default or the column the user sorts by.
func TestTheScopeDoesNotOrder(t *testing.T) {
	conn, err := db.Open(db.Config{URL: "offline:"}, offline{})
	if err != nil {
		t.Fatal(err)
	}
	ctx := conn.Context(context.Background())

	query, err := scope(ctx, nil, model.Query[Record]())
	if err != nil {
		t.Fatal(err)
	}
	compiled, _, err := query.ToSQL(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(strings.ToLower(compiled), "order by") {
		t.Errorf("sql = %s, want no order", compiled)
	}
}
