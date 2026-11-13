fn tick(ctx) {
    for c in ctx.contacts {if c.entered && c.tags.contains("player") {return #{actions:[#{op:"game",values:#{health:ctx.game.health-25}}]};}}
    return #{actions:[]};
}