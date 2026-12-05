package panel

import (
	"context"
	"crypto/rand"
	"encoding/hex"
	"fmt"
	"mime"
	"net/http"
	"path"
	"reflect"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/gabriel-vasile/mimetype"
	"go.laravel.com/auth"
	"go.laravel.com/storage"
	"go.laravel.com/validation"
	"go.laravel.com/web"
)

const (
	defaultMaxSize  int64 = 10 * 1024 * 1024
	defaultMaxFiles       = 10
	stagingRoot           = "panel-uploads"
	stagingLifetime       = 24 * time.Hour
	thumbConversion       = "thumb"
)

type MediaItem struct {
	ID        int64
	Name      string
	Size      int64
	MimeType  string
	Thumbnail bool
}

type StagedUpload struct {
	Token    string
	Name     string
	MimeType string
	Disk     string
	Key      string
	Size     int64
}

type MediaSlot struct {
	ID     int64
	Upload *StagedUpload
}

type MediaHooks[M any] struct {
	Load func(ctx context.Context, record M) ([]MediaItem, error)
	Sync func(ctx context.Context, record M, slots []MediaSlot) error
	Open func(ctx context.Context, record M, id int64, conversion string) (*web.Response, error)
}

type mediaHooks struct {
	load func(ctx context.Context, record any) ([]MediaItem, error)
	sync func(ctx context.Context, record any, slots []MediaSlot) error
	open func(ctx context.Context, record any, id int64, conversion string) (*web.Response, error)
}

type mediaReference struct {
	id    int64
	token string
}

func mediaField[M any](component, label, attribute string, hooks MediaHooks[M], maxFiles int) Field {
	return Field{
		component: component,
		label:     label,
		attribute: attribute,
		maxSize:   defaultMaxSize,
		maxFiles:  maxFiles,
		media: &mediaHooks{
			load: func(ctx context.Context, record any) ([]MediaItem, error) {
				return hooks.Load(ctx, record.(M))
			},
			sync: func(ctx context.Context, record any, slots []MediaSlot) error {
				return hooks.Sync(ctx, record.(M), slots)
			},
			open: func(ctx context.Context, record any, id int64, conversion string) (*web.Response, error) {
				return hooks.Open(ctx, record.(M), id, conversion)
			},
		},
	}
}

func Image[M any](label, attribute string, hooks MediaHooks[M]) Field {
	return mediaField("image", label, attribute, hooks, 1)
}

func Images[M any](label, attribute string, hooks MediaHooks[M]) Field {
	field := mediaField("images", label, attribute, hooks, defaultMaxFiles)
	field.hideIndex = true

	return field
}

func File[M any](label, attribute string, hooks MediaHooks[M]) Field {
	field := mediaField("file", label, attribute, hooks, 1)
	field.hideIndex = true

	return field
}

func (f Field) Accept(mimeTypes ...string) Field {
	f.accept = slices.Clone(mimeTypes)

	return f
}

func (f Field) MaxSize(bytes int64) Field {
	f.maxSize = bytes

	return f
}

func (f Field) MaxFiles(count int) Field {
	f.maxFiles = count

	return f
}

func (f Field) isMedia() bool {
	return f.media != nil
}

func (f Field) mediaDescriptor(descriptor map[string]any) {
	accept := f.accept
	if accept == nil {
		accept = []string{}
	}
	descriptor["accept"] = accept
	descriptor["max_size"] = f.maxSize
	if f.component == "images" {
		descriptor["max_files"] = f.maxFiles
	}
}

func (f Field) invalidMessage() string {
	return f.selectedMessage()
}

func (f Field) checkMedia(value any) ([]any, string) {
	posted, ok := value.([]any)
	if !ok {
		return nil, f.invalidMessage()
	}
	if len(posted) > f.maxFiles {
		return nil, f.message("max_files", "The :attribute field must not have more than :max items.", ":max", strconv.Itoa(f.maxFiles))
	}
	references := make([]any, 0, len(posted))
	seen := make(map[mediaReference]bool, len(posted))
	for _, item := range posted {
		reference, ok := parseMediaReference(item)
		if !ok || seen[reference] {
			return nil, f.invalidMessage()
		}
		seen[reference] = true
		references = append(references, reference)
	}

	return references, ""
}

func parseMediaReference(item any) (mediaReference, bool) {
	object, ok := item.(map[string]any)
	if !ok || len(object) != 1 {
		return mediaReference{}, false
	}
	if token, ok := object["upload"].(string); ok && validToken(token) {
		return mediaReference{token: token}, true
	}
	id, ok := object["id"].(float64)
	if !ok || id < 1 || id != float64(int64(id)) {
		return mediaReference{}, false
	}

	return mediaReference{id: int64(id)}, true
}

func validToken(token string) bool {
	if len(token) != 64 {
		return false
	}
	_, err := hex.DecodeString(token)

	return err == nil
}

type uploadDiskKey struct{}

type panelPathKey struct{}

func uploadDisk(ctx context.Context) string {
	name, _ := ctx.Value(uploadDiskKey{}).(string)
	if name == "" {
		return "local"
	}

	return name
}

func panelPath(ctx context.Context) string {
	value, _ := ctx.Value(panelPathKey{}).(string)

	return value
}

func stagingDirectory(ctx context.Context, resource, attribute, token string) string {
	return path.Join(stagingRoot, auth.ID(ctx), resource, attribute, token)
}

func safeFileName(name string) string {
	cleaned := strings.Map(func(character rune) rune {
		if strings.ContainsRune("/\\:\x00", character) || character < ' ' {
			return '-'
		}

		return character
	}, path.Base(name))
	if cleaned == "" || cleaned == "." || cleaned == ".." {
		return "file"
	}

	return cleaned
}

func newToken() (string, error) {
	random := make([]byte, 32)
	if _, err := rand.Read(random); err != nil {
		return "", err
	}

	return hex.EncodeToString(random), nil
}

func uploadFailure(message string) *web.Response {
	return web.JSON(map[string]any{"errors": map[string]string{"file": message}}).WithStatus(http.StatusUnprocessableEntity)
}

func extensionsOf(mimeTypes []string) string {
	extensions := make([]string, 0, len(mimeTypes))
	for _, mimeType := range mimeTypes {
		known := mimetype.Lookup(mimeType)
		if known == nil || known.Extension() == "" {
			extensions = append(extensions, mimeType)
			continue
		}
		extensions = append(extensions, strings.TrimPrefix(known.Extension(), "."))
	}

	return strings.Join(extensions, ", ")
}

func (f Field) uploadProblem(file *web.Upload) string {
	if file == nil {
		return "The file field is required."
	}
	if len(f.accept) > 0 && !slices.Contains(f.accept, file.ContentType()) {
		return fmt.Sprintf("The file field must be a file of type: %s.", extensionsOf(f.accept))
	}
	if file.Size > f.maxSize {
		return fmt.Sprintf("The file field must not be greater than %d kilobytes.", f.maxSize/1024)
	}

	return ""
}

func (p *Panel) upload(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	ctx := r.Context()
	allowed, err := definition.listed(ctx)
	if err != nil {
		return web.Fail(err)
	}
	field, ok := uploadableField(definition, r.PathValue("field"))
	if !allowed || !ok {
		return web.Abort(http.StatusForbidden)
	}
	input, err := r.Bind[struct {
		File *web.Upload `json:"file"`
	}]()
	if err != nil {
		return web.Fail(err)
	}
	if problem := field.uploadProblem(input.File); problem != "" {
		return uploadFailure(problem)
	}

	return stageUpload(ctx, definition.ResourceKey(), field.attribute, input.File)
}

func (p *Panel) actionUpload(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	ctx := r.Context()
	allowed, err := definition.listed(ctx)
	if err != nil {
		return web.Fail(err)
	}
	gated, err := actionGated(ctx, definition.ResourceKey(), r.PathValue("action"))
	if err != nil {
		return web.Fail(err)
	}
	field, ok := definition.actionMediaField(r.PathValue("action"), r.PathValue("field"))
	if !allowed || !gated || !ok {
		return web.Abort(http.StatusForbidden)
	}
	input, err := r.Bind[struct {
		File *web.Upload `json:"file"`
	}]()
	if err != nil {
		return web.Fail(err)
	}
	if problem := field.uploadProblem(input.File); problem != "" {
		return uploadFailure(problem)
	}

	return stageUpload(ctx, definition.ResourceKey(), field.attribute, input.File)
}

func uploadableField(definition ResourceDefinition, attribute string) (Field, bool) {
	for _, field := range definition.fieldList() {
		if field.attribute == attribute && field.isMedia() && field.editable() {
			return field, true
		}
	}

	return Field{}, false
}

func stageUpload(ctx context.Context, resource, attribute string, file *web.Upload) *web.Response {
	token, err := newToken()
	if err != nil {
		return web.Fail(err)
	}
	opened, err := file.Open()
	if err != nil {
		return web.Fail(err)
	}
	defer opened.Close()
	name := safeFileName(file.Name)
	key := path.Join(stagingDirectory(ctx, resource, attribute, token), name)
	if err := storage.From(ctx).Disk(uploadDisk(ctx)).WriteStream(ctx, key, opened); err != nil {
		return web.Fail(err)
	}

	return web.JSON(map[string]any{
		"token":     token,
		"name":      name,
		"size":      file.Size,
		"mime_type": file.ContentType(),
	})
}

func resolveStaged(ctx context.Context, resource, attribute, token string) (StagedUpload, bool, error) {
	diskName := uploadDisk(ctx)
	disk := storage.From(ctx).Disk(diskName)
	directory := stagingDirectory(ctx, resource, attribute, token)
	for key, err := range disk.Files(ctx, directory) {
		if err != nil {
			return StagedUpload{}, false, err
		}
		modified, err := disk.LastModified(ctx, key)
		if err != nil {
			return StagedUpload{}, false, err
		}
		if time.Since(modified) > stagingLifetime {
			return StagedUpload{}, false, nil
		}
		content, err := disk.Get(ctx, key)
		if err != nil {
			return StagedUpload{}, false, err
		}

		return StagedUpload{
			Token:    token,
			Name:     path.Base(key),
			MimeType: strings.SplitN(mimetype.Detect(content).String(), ";", 2)[0],
			Disk:     diskName,
			Key:      key,
			Size:     int64(len(content)),
		}, true, nil
	}

	return StagedUpload{}, false, nil
}

func (res Resource[M, U]) saveMedia(ctx context.Context, record M, field Field, references []any) error {
	current, err := field.media.load(ctx, record)
	if err != nil {
		return err
	}
	owned := make(map[int64]bool, len(current))
	for _, item := range current {
		owned[item.ID] = true
	}
	slots := make([]MediaSlot, 0, len(references))
	for _, item := range references {
		reference := item.(mediaReference)
		if reference.token == "" {
			if !owned[reference.id] {
				return mediaInputError(field)
			}
			slots = append(slots, MediaSlot{ID: reference.id})
			continue
		}
		staged, found, err := resolveStaged(ctx, res.Key, field.attribute, reference.token)
		if err != nil {
			return err
		}
		if !found {
			return mediaInputError(field)
		}
		slots = append(slots, MediaSlot{Upload: &staged})
	}

	return field.media.sync(ctx, record, slots)
}

func mediaInputError(field Field) error {
	var invalid validation.Errors
	invalid.Add(field.attribute, field.invalidMessage())

	return &web.InputError{Fields: invalid}
}

func (res Resource[M, U]) clearStaged(ctx context.Context, lists map[string][]any) {
	disk := storage.From(ctx).Disk(uploadDisk(ctx))
	for _, field := range res.Fields {
		if !field.isMedia() {
			continue
		}
		for _, item := range lists[field.attribute] {
			reference := item.(mediaReference)
			if reference.token == "" {
				continue
			}
			disk.DeleteDirectory(ctx, stagingDirectory(ctx, res.Key, field.attribute, reference.token))
		}
	}
}

func (res Resource[M, U]) mediaValues(ctx context.Context, record M, field Field) ([]any, error) {
	items, err := field.media.load(ctx, record)
	if err != nil {
		return nil, err
	}
	id := reflect.ValueOf(record).FieldByIndex(columnsOf[M]()["id"]).Int()
	values := make([]any, 0, len(items))
	for _, item := range items {
		url := fmt.Sprintf("%s/resources/%s/%d/media/%d", panelPath(ctx), res.Key, id, item.ID)
		var thumbnail any
		if item.Thumbnail && field.component != "file" {
			thumbnail = url + "/" + thumbConversion
		}
		values = append(values, map[string]any{
			"id":            item.ID,
			"name":          item.Name,
			"size":          item.Size,
			"mime_type":     item.MimeType,
			"url":           url,
			"thumbnail_url": thumbnail,
		})
	}

	return values, nil
}

func (res Resource[M, U]) serveMedia(ctx context.Context, id, mediaID int64, conversion string) (*web.Response, error) {
	if conversion != "" && conversion != thumbConversion {
		return web.Abort(http.StatusNotFound), nil
	}
	as := auth.User[U](ctx)
	record, err := res.find(ctx, as, id)
	if err != nil {
		return nil, err
	}
	if err := res.authorize(ctx, as, res.Policy.View, &record); err != nil {
		return nil, err
	}
	for _, field := range res.Fields {
		if !field.isMedia() || !field.visibleIn("detail") {
			continue
		}
		items, err := field.media.load(ctx, record)
		if err != nil {
			return nil, err
		}
		index := slices.IndexFunc(items, func(item MediaItem) bool {
			return item.ID == mediaID
		})
		if index < 0 {
			continue
		}
		if conversion == thumbConversion && (!items[index].Thumbnail || field.component == "file") {
			return web.Abort(http.StatusNotFound), nil
		}

		response, err := field.media.open(ctx, record, mediaID, conversion)
		if err != nil || response == nil {
			return response, err
		}

		return guardedMedia(response, items[index]), nil
	}

	return web.Abort(http.StatusNotFound), nil
}

var inlineMimeTypes = []string{"image/png", "image/jpeg", "image/gif", "image/webp", "image/avif", "application/pdf"}

func guardedMedia(response *web.Response, item MediaItem) *web.Response {
	response = response.WithHeader("X-Content-Type-Options", "nosniff")
	if slices.Contains(inlineMimeTypes, item.MimeType) {
		return response
	}

	return response.WithHeader("Content-Disposition", mime.FormatMediaType("attachment", map[string]string{"filename": item.Name}))
}

func (p *Panel) media(r *web.Request) *web.Response {
	definition, found := p.resource(r)
	if !found {
		return web.Abort(http.StatusNotFound)
	}
	id, err := r.PathInt("id")
	if err != nil {
		return web.Abort(http.StatusNotFound)
	}
	mediaID, err := r.PathInt("media")
	if err != nil {
		return web.Abort(http.StatusNotFound)
	}
	response, err := definition.serveMedia(r.Context(), id, mediaID, r.PathValue("conversion"))
	if err != nil {
		return web.Fail(err)
	}

	return response
}
