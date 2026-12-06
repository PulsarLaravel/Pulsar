package panel

import (
	"context"
	"fmt"
	"net/url"
	"reflect"

	laravel "go.laravel.com"
	"go.laravel.com/db"
	"go.laravel.com/pagination"
	"go.laravel.com/web"
)

type ActionInfo struct {
	Key   string
	Label string
}

type ResourceDefinition interface {
	ResourceKey() string
	ResourceLabel() string
	ActionList() []ActionInfo
	ColumnValues(record any) map[string]any
	ColumnLabels() map[string]string
	MorphName() string
	ScopedIDs(ctx context.Context) (*db.Query, error)
	Validate() error
	navLabel() string
	navGroup() string
	navIcon() string
	navSection() string
	listed(ctx context.Context) (bool, error)
	index(ctx context.Context, search string, page pagination.Page, params url.Values) (map[string]any, error)
	lens(ctx context.Context, key, search string, page pagination.Page, params url.Values) (map[string]any, bool, error)
	show(ctx context.Context, id int64, params relationParams) (map[string]any, recordCrumb, error)
	form(ctx context.Context, path string, id *int64, via viaParent) (map[string]any, recordCrumb, error)
	store(ctx context.Context, values map[string]any) (int64, error)
	replace(ctx context.Context, id int64, values map[string]any) error
	remove(ctx context.Context, id int64) error
	fieldList() []Field
	userType() reflect.Type
	related(ctx context.Context, ids []int64) (map[int64]string, map[int64]bool, error)
	inScope(ctx context.Context, id int64) (bool, error)
	relationOptions(ctx context.Context) ([]Option, error)
	relationIndex(ctx context.Context, link relationLink, parentID int64, search string, page pagination.Page) (map[string]any, error)
	morphValue(name, parentKey string) (string, bool)
	singularLabel() string
	runAction(ctx context.Context, key string, body map[string]any) (actionOutcome, bool, error)
	actionMediaField(key, attribute string) (Field, bool)
	serveMedia(ctx context.Context, id, mediaID int64, conversion string) (*web.Response, error)
	exportRows(ctx context.Context, search string, params url.Values, format string) ([]string, [][]any, error)
	importRows(ctx context.Context, headers []string, rows [][]any, format string) (int, []string, error)
	tools(singular func(key string) string) []tool
	recordTitle(ctx context.Context, id int64) (string, bool, error)
	globalSearch(ctx context.Context, term string) ([]map[string]any, error)
	isLive() bool
	parentField() (Field, bool)
	loadCrumb(ctx context.Context, id int64) (recordCrumb, bool, error)
	changeListeners(changed func(ctx context.Context, key string) error) []laravel.Listener
}

func validateResources(definitions []ResourceDefinition) error {
	seen := make(map[string]bool, len(definitions))
	for _, definition := range definitions {
		if err := definition.Validate(); err != nil {
			return err
		}
		key := definition.ResourceKey()
		if seen[key] {
			return fmt.Errorf("panel: two resources use the key %q", key)
		}
		seen[key] = true
	}

	return validateRelations(definitions)
}
