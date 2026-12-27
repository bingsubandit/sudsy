<template>
  <MyCard :title="t" @click="go" :card-title="c" card-sub="s" my-prop="p"
    :ok="1" viewBox="0 0 1 1"
    :card-other="o">
    <template #head>h</template>
    <template v-slot="p">d</template>
  </MyCard>
  <svg :viewBox="v"></svg>
</template>
