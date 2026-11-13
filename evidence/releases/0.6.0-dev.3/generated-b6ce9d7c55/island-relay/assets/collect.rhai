fn tick(ctx) {
    for c in ctx.contacts {
        if c.entered && c.tags.contains("player") {
            return #{actions:[#{op:"game",values:#{score:ctx.game.score+1}},#{op:"sound",asset:ctx.params.sound},#{op:"despawn"}]};
        }
    }
    return #{actions:[#{op:"rotate",degrees:[0.0,45.0*ctx.dt,0.0]}]};
}