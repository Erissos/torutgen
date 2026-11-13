fn tick(ctx) {
    let actions=[#{op:"game",values:#{hud:"ISLAND RELAY | Cross the islands, collect the avocado and reach the beacon. WASD move · Space jump · R restart",title:"Island Relay"}}];
    for actor in ctx.actors {if actor.tags.contains("player") && actor.position[1]< -5.0 {actions.push(#{op:"game",values:#{phase:"lost"}});}}
    if ctx.game.time>=45.0 {actions.push(#{op:"game",values:#{phase:"lost"}});}
    return #{actions:actions};
}