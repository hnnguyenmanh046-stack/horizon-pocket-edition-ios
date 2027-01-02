package dev.horizonlab.platform.modules;

import dev.horizonlab.platform.HorizonClient;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * Horizon Modules' own 2D menu, drawn with Horizon's GuiGraphicsExtractor
 * (rectangles and text only, no textures or assets): category tabs, a module list
 * with on/off state, a settings panel for the selected module, and a save button.
 * Every click writes through {@link HorizonModuleStore#save()} immediately, so
 * reopening shows the saved values. This is not Mod Menu's screen and uses no
 * Meteor code or assets.
 */
public final class HorizonModuleGui extends Screen {
    private static final int HEADER = 22;
    private static final int TABS = 22;
    private static final int ROW = 18;
    private static final HorizonModule.Category[] CATEGORIES = {
        HorizonModule.Category.MOVEMENT, HorizonModule.Category.PLAYER,
        HorizonModule.Category.WORLD, HorizonModule.Category.CHAT,
        HorizonModule.Category.AUTOMATION
    };

    private int category;
    private HorizonModule selected;

    public HorizonModuleGui() {
        super(Component.literal("Horizon Modules"));
    }

    private List<HorizonModule> visible() {
        List<HorizonModule> out = new ArrayList<>();
        for (HorizonModule m : HorizonModules.all().values()) {
            if (m.category == CATEGORIES[category]) out.add(m);
        }
        return out;
    }

    private int tabWidth() { return Math.max(40, (width - 20) / CATEGORIES.length); }
    private int listX() { return 10; }
    private int listW() { return Math.max(80, width / 2 - 16); }
    private int panelX() { return listX() + listW() + 8; }
    private int panelW() { return Math.max(60, width - panelX() - 10); }
    private int rowY(int i) { return HEADER + TABS + 6 + i * ROW; }
    private int saveY() { return height - 24; }

    @Override
    public void extractRenderState(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float partialTick) {
        background(graphics);
        labels(graphics);
    }

    private void background(GuiGraphicsExtractor graphics) {
        graphics.fill(0, 0, width, height, 0xE810141C);
        graphics.fill(0, 0, width, HEADER, 0xFF1B2738);
        graphics.fill(0, HEADER, width, HEADER + TABS, 0xFF141D2A);
        for (int i = 0; i < CATEGORIES.length; i++) {
            int x0 = 10 + i * tabWidth();
            graphics.fill(x0, HEADER + 2, x0 + tabWidth() - 3, HEADER + TABS - 2,
                    i == category ? 0xFF3B6EA5 : 0xFF26344A);
        }
        List<HorizonModule> rows = visible();
        for (int i = 0; i < rows.size(); i++) {
            HorizonModule m = rows.get(i);
            int y = rowY(i);
            if (y + ROW > saveY() - 4) break;
            graphics.fill(listX(), y, listX() + listW(), y + ROW - 2,
                    m == selected ? 0xFF35547A : (m.enabled() ? 0xFF24384F : 0xFF1C2635));
        }
        graphics.fill(panelX(), HEADER + TABS + 6, panelX() + panelW(), saveY() - 4, 0xFF1A2636);
        if (selected != null) {
            int y = HEADER + TABS + 14;
            for (Object ignored : selected.settings().keySet()) {
                graphics.fill(panelX() + 4, y, panelX() + panelW() - 4, y + ROW - 3, 0xFF26374E);
                y += ROW;
            }
        }
        graphics.fill(width / 2 - 50, saveY(), width / 2 + 50, saveY() + 18, 0xFF3B6EA5);
    }

    private void labels(GuiGraphicsExtractor graphics) {
        var client = HorizonClient.minecraft();
        var font = client != null ? client.font : null;
        if (font == null) return;
        graphics.text(font, Component.literal("Horizon Modules"), 10, 6, 0xFFFFFFFF, false);
        graphics.text(font, Component.literal("Singleplayer / own server only"),
                width - 168, 6, 0xFFFFCC88, false);
        for (int i = 0; i < CATEGORIES.length; i++) {
            graphics.text(font, Component.literal(CATEGORIES[i].title),
                    14 + i * tabWidth(), HEADER + 6, 0xFFFFFFFF, false);
        }
        List<HorizonModule> rows = visible();
        for (int i = 0; i < rows.size(); i++) {
            HorizonModule m = rows.get(i);
            int y = rowY(i);
            if (y + ROW > saveY() - 4) break;
            graphics.text(font, Component.literal((m.enabled() ? "[ON] " : "[ ]  ") + m.label),
                    listX() + 6, y + 4, m.enabled() ? 0xFFCCFFCC : 0xFFCCCCCC, false);
        }
        if (selected != null) {
            graphics.text(font, Component.literal(selected.label),
                    panelX() + 6, HEADER + TABS + 8, 0xFFFFEEAA, false);
            int y = HEADER + TABS + 18;
            for (Map.Entry<String, Object> e : selected.settings().entrySet()) {
                graphics.text(font, Component.literal(e.getKey() + ": " + valueOf(e.getValue())),
                        panelX() + 8, y, 0xFFFFFFFF, false);
                y += ROW;
            }
        } else {
            graphics.text(font, Component.literal("Select a module"),
                    panelX() + 8, HEADER + TABS + 18, 0xFFAAAAAA, false);
        }
        graphics.text(font, Component.literal("Save & Close"),
                width / 2 - 38, saveY() + 5, 0xFFFFFFFF, false);
    }

    private static String valueOf(Object v) {
        if (v instanceof Boolean b) return b ? "true" : "false";
        if (v instanceof Double d) return String.format(java.util.Locale.ROOT, "%.2f", d);
        return String.valueOf(v);
    }

    @Override
    public boolean mouseClicked(net.minecraft.client.input.MouseButtonEvent event, boolean twice) {
        if (event.button() != 0) return super.mouseClicked(event, twice);
        int mx = (int) event.x(), my = (int) event.y();
        if (my >= saveY() && my < saveY() + 18 && Math.abs(mx - width / 2) <= 50) {
            if (HorizonModules.store() != null) HorizonModules.store().save();
            HorizonClient.setScreen(null);
            return true;
        }
        if (my >= HEADER && my < HEADER + TABS) {
            int i = (mx - 10) / tabWidth();
            if (i >= 0 && i < CATEGORIES.length) {
                category = i;
                selected = null;
                return true;
            }
        }
        List<HorizonModule> rows = visible();
        for (int i = 0; i < rows.size(); i++) {
            HorizonModule m = rows.get(i);
            int y = rowY(i);
            if (y + ROW > saveY() - 4) break;
            if (mx >= listX() && mx < listX() + listW() && my >= y && my < y + ROW - 2) {
                if (selected == m) {
                    m.enabled(!m.enabled());
                    if (HorizonModules.store() != null) HorizonModules.store().save();
                } else {
                    selected = m;
                }
                return true;
            }
        }
        if (selected != null && mx >= panelX() && mx < panelX() + panelW()) {
            int y = HEADER + TABS + 14;
            for (Map.Entry<String, Object> e : selected.settings().entrySet()) {
                if (my >= y && my < y + ROW - 3) {
                    Object cur = e.getValue();
                    if (cur instanceof Boolean b) selected.set(e.getKey(), !b);
                    else if (cur instanceof Number n) {
                        double next = n.doubleValue() + 0.5;
                        if (next > 10.0) next = 0.0;
                        selected.set(e.getKey(), next);
                    }
                    if (HorizonModules.store() != null) HorizonModules.store().save();
                    return true;
                }
                y += ROW;
            }
        }
        return true;
    }

    @Override
    public boolean keyPressed(net.minecraft.client.input.KeyEvent event) {
        if (event.key() == 256) { // Escape
            if (HorizonModules.store() != null) HorizonModules.store().save();
            HorizonClient.setScreen(null);
            return true;
        }
        return super.keyPressed(event);
    }
}
