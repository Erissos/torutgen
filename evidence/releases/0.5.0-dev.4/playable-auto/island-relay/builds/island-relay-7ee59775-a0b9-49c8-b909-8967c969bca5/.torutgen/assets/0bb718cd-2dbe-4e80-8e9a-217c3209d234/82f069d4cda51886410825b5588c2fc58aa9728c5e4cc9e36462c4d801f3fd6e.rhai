fn tick(ctx) {
    let actions=[#{op:"game",values:#{hud:"HARVEST RUN | Collect 5 avocados, then reach the green gate. WASD move · Space jump · R restart",title:"Harvest Run"}}];
    if ctx.game.time>=90.0 || ctx.game.health<=0 {actions.push(#{op:"game",values:#{phase:"lost"}});}
    return #{actions:actions};
}