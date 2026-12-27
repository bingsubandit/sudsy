{#each items as item (item)}
  <p>{item}</p>
{/each}
{#each items as item (item.id)}
  <p>{item}</p>
{/each}
{#each items as { id, name }, i (id)}{name}{/each}
