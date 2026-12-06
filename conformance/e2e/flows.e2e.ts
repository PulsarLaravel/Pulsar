import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { expect, type Page, test } from "@playwright/test";

const photo = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../../docs/fleet-media/acme-logo.png"));

test.describe.configure({ mode: "serial" });

async function signIn(page: Page) {
  await page.goto("/admin/login");
  await page.getByLabel("Email").fill("admin@fleet.test");
  await page.getByLabel("Password").fill("password");
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/\/admin$/);
}

async function pickNextMonthDay(page: Page, label: string, day: string) {
  await page.getByRole("alertdialog").getByRole("button", { name: label }).click();
  await page.getByRole("button", { name: /next month/i }).click();
  await page.getByRole("button", { name: new RegExp(`\\b${day}, \\d{4}`) }).click();
}

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("the dashboard shows the fleet metrics", async ({ page }) => {
  for (const title of ["Vehicles out today", "Completed reservations", "Reservations per day", "Vehicles by status", "Vehicles by fuel type", "Utilization per location"]) {
    await expect(page.getByText(title, { exact: true })).toBeVisible();
  }
});

test("filters open in a popover and narrow the list", async ({ page }) => {
  await page.goto("/admin/resources/vehicles");

  await page.getByRole("button", { name: "Filters" }).click();
  await page.getByRole("combobox", { name: "Fuel type" }).selectOption({ label: "EV" });
  await expect(page).toHaveURL(/filter_fuel_type=ev/);
  await expect(page.getByRole("button", { name: "Filters, 1 active" })).toBeVisible();
  await expect(page.getByRole("combobox", { name: "Fuel type" })).toBeVisible();
  await expect(page.getByRole("row").filter({ hasText: /FLT-00(03|09)/ })).toHaveCount(2);
  await expect(page.getByText("FLT-0001")).toHaveCount(0);

  await page.getByRole("button", { name: "Reset filters" }).click();
  await expect(page).not.toHaveURL(/filter_fuel_type/);
  await expect(page.getByText("FLT-0001")).toBeVisible();
});

test("a lens lists its rows", async ({ page }) => {
  await page.goto("/admin/resources/vehicles");
  await page.getByRole("link", { name: "High mileage" }).click();

  await expect(page).toHaveURL(/\/lenses\/high-mileage/);
  await expect(page.getByText("FLT-0010")).toBeVisible();
  await expect(page.getByText("FLT-0002")).toBeVisible();
  await expect(page.getByText("FLT-0001")).toHaveCount(0);
});

test("checking a reservation out and in, with a damage photo", async ({ page }) => {
  await page.goto("/admin/resources/reservations/13");

  await page.getByRole("button", { name: "Check out" }).click();
  const checkOut = page.getByRole("alertdialog");
  await checkOut.getByLabel(/Odometer/).fill("9000");
  await checkOut.getByLabel(/Fuel/).fill("80");
  await checkOut.getByRole("button", { name: "Check out" }).click();
  await expect(page.getByText("Check out: done.")).toBeVisible();

  await page.getByRole("button", { name: "Check in" }).click();
  const checkIn = page.getByRole("alertdialog");
  await checkIn.getByLabel(/Odometer/).fill("9400");
  await checkIn.getByLabel(/Fuel/).fill("60");
  await checkIn.getByLabel("Damage photos").setInputFiles({ name: "scratch.png", mimeType: "image/png", buffer: photo });
  await expect(checkIn.getByText("scratch.png")).toBeVisible();
  await checkIn.getByRole("button", { name: "Check in" }).click();
  await expect(page.getByText("Check in: done.")).toBeVisible();

  await page.reload();
  await expect(page.getByRole("definition").filter({ hasText: /^Completed$/ })).toBeVisible();
  await expect(page.getByRole("img", { name: "scratch.png" })).toBeVisible();
});

test("assigning a driver from another location is refused, then a free one is assigned", async ({ page }) => {
  await page.goto("/admin/resources/reservations/20");

  await page.getByRole("button", { name: "Assign driver" }).click();
  const dialog = page.getByRole("alertdialog");
  await dialog.getByLabel("Driver").selectOption({ label: "Marcus Bell" });
  await dialog.getByRole("button", { name: "Assign driver" }).click();
  await expect(dialog.getByText("That driver is based at another location.")).toBeVisible();

  await dialog.getByLabel("Driver").selectOption({ label: "Tomás Rivera" });
  await dialog.getByRole("button", { name: "Assign driver" }).click();
  await expect(page.getByText("Assign driver: done.")).toBeVisible();
  await expect(page.getByRole("link", { name: "Tomás Rivera" })).toBeVisible();
});

test("taking a vehicle out of rotation creates an unavailability", async ({ page }) => {
  await page.goto("/admin/resources/vehicles/3");

  await page.getByRole("button", { name: "Take out of rotation" }).click();
  const dialog = page.getByRole("alertdialog");
  await pickNextMonthDay(page, "From", "20th");
  await pickNextMonthDay(page, "Until", "23rd");
  await dialog.getByLabel("Reason").selectOption({ label: "Cleaning" });
  await dialog.getByRole("button", { name: "Take out of rotation" }).click();
  await expect(page.getByText("Take out of rotation: done.")).toBeVisible();

  await page.goto("/admin/resources/unavailabilities");
  await expect(page.getByRole("row").filter({ hasText: "FLT-0003" })).toHaveCount(1);
});

test("the assistant asks before acting and acts on confirm", async ({ page }) => {
  await page.goto("/admin/resources/reservations/16");
  await expect(page.getByRole("link", { name: "Grace Kim" })).toBeVisible();

  await page.getByRole("button", { name: "Assistant" }).click();
  const assistant = page.getByRole("complementary", { name: "Assistant" });
  await assistant.getByLabel("Message").fill("Remove the driver from this reservation.");
  await assistant.getByRole("button", { name: "Send" }).click();
  const confirmation = assistant.getByRole("group", { name: "Confirm action" });
  await expect(confirmation).toBeVisible();
  await confirmation.getByRole("button", { name: "Confirm" }).click();
  await expect(assistant.getByText("The driver is removed.")).toBeVisible();

  await page.reload();
  await expect(page.getByRole("link", { name: "Grace Kim" })).toHaveCount(0);
});

test("a token from the tokens page calls tools over MCP", async ({ page, request }) => {
  await page.goto("/admin/tokens");
  await page.getByLabel("Name").fill("Browser flows");
  await page.getByRole("button", { name: "Create token" }).click();
  const token = (await page.getByRole("status").locator("code").textContent())?.trim() ?? "";
  expect(token).not.toBe("");

  const call = (method: string, params: object) =>
    request.post("/admin/mcp", { headers: { authorization: `Bearer ${token}` }, data: { jsonrpc: "2.0", id: 1, method, params } });
  const listed = await (await call("tools/list", {})).json();
  const got = await (await call("tools/call", { name: "vehicles_get", arguments: { id: 1 } })).json();

  expect(listed.result.tools.map((tool: { name: string }) => tool.name)).toContain("reservations_assign_driver");
  expect(JSON.stringify(got.result.content)).toContain("FLT-0001");
});

test("a record's breadcrumbs, tabs and collapsed cards", async ({ page }) => {
  await page.goto("/admin/resources/vehicles/1");

  const trail = page.getByRole("navigation", { name: "Breadcrumb" });
  await expect(trail.getByRole("link", { name: "Acme O'Hare Garage" })).toBeVisible();
  await expect(trail.getByText("2026 Mercedes-Benz S-Class · FLT-0001")).toHaveAttribute("aria-current", "page");

  const bookings = page.getByRole("region", { name: "Bookings" });
  await expect(bookings.getByRole("tab", { name: /Reservations \d+/ })).toHaveAttribute("aria-selected", "true");
  await bookings.getByRole("tab", { name: "Unavailabilities" }).click();
  await expect(bookings.getByRole("tab", { name: /Unavailabilities \d+/ })).toBeVisible();

  const activity = page.getByRole("region", { name: "Activity" });
  await expect(activity.getByRole("button", { name: "Activity" })).toHaveAttribute("aria-expanded", "false");
  await activity.getByRole("button", { name: "Activity" }).click();
  await expect(activity.getByRole("table")).toBeVisible();

  await trail.getByRole("link", { name: "Acme O'Hare Garage" }).click();
  await expect(page).toHaveURL(/\/admin\/resources\/locations\/1$/);
});

test("creating from a card stays on the parent page", async ({ page }) => {
  await page.goto("/admin/resources/companies/1");

  const locations = page.getByRole("region", { name: "Locations" });
  await locations.getByRole("link", { name: "Create location" }).click();
  const dialog = page.getByRole("dialog", { name: "Create location" });
  await dialog.getByRole("button", { name: "Create Location" }).click();
  await expect(dialog.getByText("The name field is required.")).toBeVisible();

  await dialog.getByLabel("Name").fill("Midway Garage");
  await dialog.getByLabel("Address").fill("5700 S Cicero Ave");
  await dialog.getByLabel("City").fill("Chicago");
  await dialog.getByLabel("Timezone").fill("America/Chicago");
  await dialog.getByRole("button", { name: "Create Location" }).click();

  await expect(dialog).toBeHidden();
  await expect(page).toHaveURL(/\/admin\/resources\/companies\/1$/);
  await expect(locations.getByText("Midway Garage")).toBeVisible();
});
