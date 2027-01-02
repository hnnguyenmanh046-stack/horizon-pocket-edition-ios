package dev.horizonlab.platform;

import dev.horizonlab.platform.modules.HorizonModuleGui;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.network.chat.Component;

/**
 * Horizon's Mods page: lists every mod that offers a settings screen (Mod Menu's
 * list, without Mod Menu's own screen: the buttons open the same factories Mod Menu
 * would). It is also the parent every settings screen is made over: a mod's screen
 * goes back to it on Done, and it shows again. The list scrolls with its own
 * up/down buttons (no scrolling widget needed), and a "Horizon Modules" row opens
 * the Java bridge's own module menu. The chat {@code /modconfig} still opens any
 * of the mods' settings screens directly.
 */
public final class HorizonModsPage extends net.minecraft.client.gui.screens.Screen {
    private int offset;

    HorizonModsPage() {
        super(Component.literal("Mods"));
    }

    private List<String> ids() {
        return new ArrayList<>(HorizonClient.configScreens().keySet());
    }

    private int rows() { return Math.max(1, (height - 70) / 22); }

    private void drawList(GuiGraphicsExtractor g) {
        List<String> ids = ids();
        int top = 30;
        for (int i = 0; i < rows(); i++) {
            int index = offset + i;
            if (index >= ids.size()) break;
            String id = ids.get(index);
            String name = net.fabricmc.loader.api.FabricLoader.getInstance().getModContainer(id)
                    .map(c -> c.getMetadata().getName()).orElse(id);
            int y = top + i * 22;
            g.fill(width / 2 - 100, y, width / 2 + 100, y + 20, 0xFF26344A);
        }
    }

    @Override
    public void extractBackground(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
        drawList(g);
    }

    @Override
    public void extractLabels(GuiGraphicsExtractor g, int mouseX, int mouseY) {}

    @Override
    protected void init() {
        List<String> ids = ids();
        int top = 30;
        for (int i = 0; i < rows(); i++) {
            int index = offset + i;
            if (index >= ids.size()) break;
            String id = ids.get(index);
            String name = net.fabricmc.loader.api.FabricLoader.getInstance().getModContainer(id)
                    .map(c -> c.getMetadata().getName()).orElse(id);
            addRenderableWidget(net.minecraft.client.gui.components.Button.builder(
                    Component.literal(name), b -> HorizonClient.openSettings(id))
                    .bounds(width / 2 - 100, top + i * 22, 200, 20).build());
        }
        int bar = height - 34;
        int left = width / 2 - 100;
        if (offset > 0) {
            addRenderableWidget(net.minecraft.client.gui.components.Button.builder(
                    Component.literal("Up"), b -> { offset = Math.max(0, offset - rows()); rebuild(); })
                    .bounds(left, bar, 32, 20).build());
        }
        if (offset + rows() < ids.size()) {
            addRenderableWidget(net.minecraft.client.gui.components.Button.builder(
                    Component.literal("Down"), b -> { offset += rows(); rebuild(); })
                    .bounds(left + 36, bar, 40, 20).build());
        }
        addRenderableWidget(net.minecraft.client.gui.components.Button.builder(
                Component.literal("Horizon Modules"),
                b -> HorizonClient.setScreen(new HorizonModuleGui()))
                .bounds(left + 80, bar, 96, 20).build());
        addRenderableWidget(net.minecraft.client.gui.components.Button.builder(
                Component.translatable("gui.done"),
                b -> HorizonClient.setScreen(null))
                .bounds(width / 2 + 100 - 20, bar, 20, 20).build());
    }

    private void rebuild() {
        clearWidgets();
        init();
    }
}
