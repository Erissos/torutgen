fn tick(ctx) {
    for c in ctx.contacts {
        if !c.exited && c.tags.contains("player") && ctx.game.score>=ctx.params.required {
            return #{actions:[#{op:"game",values:#{phase:"won"}}]};
        }
    }
    return #{actions:[]};
}