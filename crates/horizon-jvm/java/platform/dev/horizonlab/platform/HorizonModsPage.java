package dev.horizonlab.platform;

/**
 * Horizon's Mods page: one button per mod that offers a settings screen (Mod Menu's
 * list, without Mod Menu's own screen: the buttons open the same factories Mod Menu
 * would). It is also the parent every settings screen is made over: a mod's screen
 * goes back to it on Done, and it shows again. Buttons past the window's bottom are
 * cut off (no scrolling yet); the chat {@code /modconfig} still opens any of them.
 */
public final class HorizonModsPage extends net.minecraft.client.gui.screens.Screen {
    HorizonModsPage() {
        super(net.minecraft.network.chat.Component.literal("Mods"));
    }

    @Override
    protected void init() {
        int y = 40;
        for (String id : HorizonClient.configScreens().keySet()) {
            String name = net.fabricmc.loader.api.FabricLoader.getInstance().getModContainer(id)
                    .map(c -> c.getMetadata().getName()).orElse(id);
            addRenderableWidget(net.minecraft.client.gui.components.Button.builder(
                    net.minecraft.network.chat.Component.literal(name),
                    b -> HorizonClient.openSettings(id))
                    .bounds(width / 2 - 100, y, 200, 20).build());
            y += 24;
        }
        addRenderableWidget(net.minecraft.client.gui.components.Button.builder(
                net.minecraft.network.chat.Component.translatable("gui.done"),
                b -> HorizonClient.setScreen(null))
                .bounds(width / 2 - 100, height - 32, 200, 20).build());
    }
}
