// Optional end-to-end check of the text and controls displayed in Chrome.
const {strict: assert} = require("node:assert");
const {execFileSync} = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium} = require("playwright-core");

async function check(browser, file) {
    const page = await browser.newPage();
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto(pathToFileURL(file).href);
    assert.deepEqual(errors, []);
    const rows = page.locator("#tree button");
    const names = ["Dock", "One  two", "One two", "雪 & <b>"];
    assert.deepEqual(await rows.allInnerTexts(), names);
    for (const [index, name] of names.entries()) {
        await rows.nth(index).click();
        assert.equal(await page.locator("#name").innerText(), name);
        assert.equal(await page.locator("dd").first().innerText(), index ? "Dock/" + name : name);
    }
    const filter = page.locator("#filter");
    await filter.fill("one  two");
    assert.deepEqual(await page.locator("#tree button:visible").allInnerTexts(), ["One  two"]);
    await filter.fill("");
    const zoom = page.locator("#zoom");
    const original = await zoom.innerText();
    await page.locator("#plus").click();
    assert.notEqual(await zoom.innerText(), original);
    await page.locator("#fit").click();
    assert.equal(await zoom.innerText(), original);
    for (const width of [320, 375, 420]) {
        await page.setViewportSize({width, height: 720});
        await page.locator("canvas").hover();
        assert.match(await page.locator("#pixel").innerText(), /RGBA 255 0 0 255$/);
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), width);
    }
    assert.deepEqual(errors, []);
}

async function checkCamera(browser, exe, dir) {
    const file = path.join(dir, "spatial.html");
    const fixtures = path.join(__dirname, "fixtures");
    execFileSync(exe, [fixtures, "res://spatial/meshes.tscn", file, "64", "32", "--3d"]);
    const page = await browser.newPage();
    await page.goto(pathToFileURL(file).href);
    assert.equal(await page.locator("#name").innerText(), "Perspective");
    assert.match(await page.locator("#details").innerText(), /Current camera\s+Yes/);
    await page.getByRole("button", {name:"Orthogonal", exact:true}).click();
    assert.match(await page.locator("#details").innerText(), /Current camera\s+No/);
    await page.getByRole("button", {name:"Pivot", exact:true}).click();
    assert.match(await page.locator("#details").innerText(), /Local origin\s+0.75, 0.5, 0/);
    execFileSync(exe, [fixtures, "res://primitive/unit.tscn", file, "30", "20", "--3d"]);
    await page.reload();
    assert.equal(await page.locator("#size").innerText(), "No active Camera3D");
}

async function main() {
    const exe = path.resolve(process.argv[2]);
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "inspect "));
    try {
        const file = path.join(dir, "snapshot.html");
        fs.writeFileSync(path.join(dir, "scene.tscn"), `[gd_scene format=3]

[node name="Dock" type="ColorRect"]
offset_right = 32.0
offset_bottom = 32.0
color = Color(1, 0, 0, 1)

[node name="One  two" type="Node2D" parent="."]
[node name="One two" type="Node2D" parent="."]
[node name="雪 & <b>" type="Node2D" parent="."]
`);
        execFileSync(exe, [dir, "res://scene.tscn", file, "32", "32"]);
        const browser = await chromium.launch({channel: "chrome"});
        try {
            await check(browser, file);
            await checkCamera(browser, exe, dir);
        } finally {
            await browser.close();
        }
    } finally {
        fs.rmSync(dir, {recursive: true, force: true});
    }
}

main().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
